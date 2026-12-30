//! Notifications that Lihua has the system show by itself: NSH has only a title and a text for them, and on a phone
//! nothing of it runs while Lihua is not open. On Apple's systems it hears all the same that one is pressed, and takes it
//! away, as if it were its own.

#[cfg(any(target_os = "ios", target_os = "android"))]
use lihua_core::{Event, Result, Store};

/// Tells of what has happened and has come due while Lihua is not open, and takes away what is no news any more.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub fn tell(store: &Store, events: &[Event]) -> Result<()> {
    tidy(|id| store.still_waits(id));
    if let Some(phrases) = store.phrases() {
        let mut notices = store.due_reminders()?;
        if cfg!(target_os = "ios") {
            // It has said these itself.
            notices.clear();
        }
        notices.extend(store.notices(events, &phrases, |span| system::time(&phrases.locale, span))?);
        system::tell(&phrases, &notices);
    }
    system::count(store.unread()?);
    Ok(())
}

/// Has the phone say at its time that something is back which the user had put off. To be called whenever that may have
/// changed while Lihua is not open.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub fn plan(store: &Store) -> Result<()> {
    if let Some(phrases) = store.phrases() {
        system::plan(&store.plan_reminders(&phrases)?);
    }
    Ok(())
}

/// Takes that back, now that Lihua is open and says it itself.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub fn stop(store: &Store) {
    if cfg!(target_os = "ios") {
        // What has come due until now was said.
        let _ = store.due_reminders();
    }
    system::plan(&[]);
}

/// Takes away what a phone has told of something that does not wait for the user any more: they have dealt with it, here
/// or on another device.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub fn tidy(waits: impl Fn(&str) -> Result<bool>) {
    let over: Vec<_> = system::lying().into_iter().filter(|id| matches!(waits(id), Ok(false))).collect();
    if !over.is_empty() {
        system::take(&over);
    }
}

/// On a computer the app does that itself.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub fn tidy(_: impl Fn(&str) -> lihua_core::Result<bool>) {}

/// Shows one with a line that stands out under the first, now or `at` some time.
#[cfg(target_vendor = "apple")]
pub fn show(id: &str, title: &str, subtitle: &str, body: &str, loud: bool, at: Option<i64>) {
    use objc2::rc::autoreleasepool;
    use objc2_foundation::{NSBundle, NSDictionary, NSNumber, NSString, ns_string};
    use objc2_user_notifications::{
        UNMutableNotificationContent, UNNotificationInterruptionLevel, UNNotificationRequest, UNNotificationSound,
        UNTimeIntervalNotificationTrigger, UNUserNotificationCenter,
    };

    // The system ends a program that asks for them and is no app, as Lihua is while somebody works on it.
    if NSBundle::mainBundle().bundleIdentifier().is_none() {
        return;
    }
    autoreleasepool(|_| {
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setSubtitle(&NSString::from_str(subtitle));
        content.setBody(&NSString::from_str(body));
        if loud {
            content.setSound(Some(&UNNotificationSound::defaultSound()));
        } else {
            content.setInterruptionLevel(UNNotificationInterruptionLevel::Passive);
        }
        // By this NSH knows its own.
        let own = NSDictionary::from_slices(&[ns_string!("nsh")], &[&*NSNumber::new_bool(true)]);
        // SAFETY: a string and a number are what such a dictionary may hold.
        unsafe { content.setUserInfo(own.cast_unchecked()) };
        let then = at.map(|at| {
            // It takes no time that is over.
            let seconds = ((at - lihua_core::now()) as f64 / 1000.0).max(1.0);
            UNTimeIntervalNotificationTrigger::triggerWithTimeInterval_repeats(seconds, false)
        });
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(id),
            &content,
            then.as_deref().map(AsRef::as_ref),
        );
        UNUserNotificationCenter::currentNotificationCenter()
            .addNotificationRequest_withCompletionHandler(&request, None);
    });
}

#[cfg(not(target_vendor = "apple"))]
pub fn show(_: &str, _: &str, _: &str, _: &str, _: bool, _: Option<i64>) {}

#[cfg(target_os = "ios")]
mod system {
    use std::{ptr::NonNull, sync::mpsc};

    use block2::RcBlock;
    use lihua_core::notice::{Notice, Phrases, Span};
    use objc2::{rc::autoreleasepool, sel};
    use objc2_foundation::{
        NSArray, NSDate, NSDateIntervalFormatter, NSLocale, NSObjectProtocol, NSString, NSTimeZone, ns_string,
    };
    use objc2_user_notifications::{UNNotification, UNUserNotificationCenter};

    pub fn tell(_: &Phrases, notices: &[Notice]) {
        // What matters most comes last, so that it lies on top. Only that lights the screen and is heard.
        for (place, Notice { id, title, subject, text, .. }) in notices.iter().enumerate().rev() {
            super::show(id, title, subject, text, place == 0, None);
        }
    }

    /// Has iOS say each at its time, and nothing else.
    pub fn plan(reminders: &[Notice]) {
        UNUserNotificationCenter::currentNotificationCenter().removeAllPendingNotificationRequests();
        for Notice { id, title, subject, text, at, .. } in reminders {
            super::show(id, title, subject, text, true, Some(*at));
        }
    }

    /// What still lies there. Not to be called on the main thread, which iOS may want for the answer.
    pub fn lying() -> Vec<String> {
        let (tell, told) = mpsc::channel();
        autoreleasepool(|_| {
            let then = RcBlock::new(move |all: NonNull<NSArray<UNNotification>>| {
                // SAFETY: iOS keeps it for as long as this runs.
                let all = unsafe { all.as_ref() };
                let _ = tell.send(all.iter().map(|one| one.request().identifier().to_string()).collect());
            });
            UNUserNotificationCenter::currentNotificationCenter().getDeliveredNotificationsWithCompletionHandler(&then);
        });
        told.recv().unwrap_or_default()
    }

    pub fn take(ids: &[String]) {
        let ids = NSArray::from_retained_slice(&ids.iter().map(|id| NSString::from_str(id)).collect::<Vec<_>>());
        UNUserNotificationCenter::currentNotificationCenter().removeDeliveredNotificationsWithIdentifiers(&ids);
    }

    /// Shows on the app's icon how much is not read yet.
    pub fn count(unread: u32) {
        let center = UNUserNotificationCenter::currentNotificationCenter();
        // Before iOS 16 that is only possible while Lihua is open, and NSH does it.
        if center.respondsToSelector(sel!(setBadgeCount:withCompletionHandler:)) {
            center.setBadgeCount_withCompletionHandler(unread as isize, None);
        }
    }

    pub fn time(locale: &str, span: Span) -> String {
        autoreleasepool(|_| {
            let format = NSDateIntervalFormatter::new();
            format.setLocale(Some(&NSLocale::localeWithLocaleIdentifier(&NSString::from_str(locale))));
            format.setDateTemplate(Some(if span.days { ns_string!("EEEMMMd") } else { ns_string!("EEEMMMdjmm") }));
            if span.days {
                format.setTimeZone(Some(&NSTimeZone::timeZoneForSecondsFromGMT(0)));
            }
            let [from, to] = [span.from, span.to].map(|at| NSDate::dateWithTimeIntervalSince1970(at as f64 / 1000.0));
            format.stringFromDate_toDate(&from, &to).to_string()
        })
    }
}

/// `android/Notices.java` does it.
#[cfg(target_os = "android")]
mod system {
    use lihua_core::notice::{Notice, Phrases, Span};
    use nsh::jni::objects::JValue;
    use serde_json::json;

    use crate::java;

    const CLASS: &str = "Notices";

    pub fn tell(phrases: &Phrases, notices: &[Notice]) {
        if notices.is_empty() {
            return;
        }
        java::ask(CLASS, |env, class, app| {
            let (channel, notices) = (env.new_string(&phrases.mail)?, env.new_string(json!(notices).to_string())?);
            let takes = "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)V";
            let given = [JValue::Object(app), JValue::Object(&channel), JValue::Object(&notices)];
            env.call_static_method(class, "show", takes, &given)?.v()
        });
    }

    /// Has Android wake Lihua when the first is due, and not at another time.
    pub fn plan(reminders: &[Notice]) {
        java::ask("Reminders", |env, class, app| {
            let given = [JValue::Object(app), JValue::Long(reminders.first().map_or(0, |first| first.at))];
            env.call_static_method(class, "plan", "(Landroid/content/Context;J)V", &given)?.v()
        });
    }

    /// What still lies there.
    pub fn lying() -> Vec<String> {
        let lying = java::ask(CLASS, |env, class, app| {
            let takes = "(Landroid/content/Context;)Ljava/lang/String;";
            let ids = env.call_static_method(class, "lying", takes, &[JValue::Object(app)])?.l()?;
            Ok(String::from(env.get_string(&ids.into())?))
        });
        lying.unwrap_or_default().split_whitespace().map(str::to_owned).collect()
    }

    pub fn take(ids: &[String]) {
        java::ask(CLASS, |env, class, app| {
            let ids = env.new_string(ids.join(" "))?;
            let takes = "(Landroid/content/Context;Ljava/lang/String;)V";
            env.call_static_method(class, "take", takes, &[JValue::Object(app), JValue::Object(&ids)])?.v()
        });
    }

    /// Android counts by itself what lies there.
    pub fn count(_: u32) {}

    pub fn time(locale: &str, Span { from, to, days }: Span) -> String {
        let time = java::ask(CLASS, |env, class, _| {
            let locale = env.new_string(locale)?;
            let given = [JValue::Object(&locale), JValue::Long(from), JValue::Long(to), JValue::Bool(days.into())];
            let time =
                env.call_static_method(class, "time", "(Ljava/lang/String;JJZ)Ljava/lang/String;", &given)?.l()?;
            Ok(String::from(env.get_string(&time.into())?))
        });
        time.unwrap_or_default()
    }
}
