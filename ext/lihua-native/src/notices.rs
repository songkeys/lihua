//! Notifications that Lihua has the system show by itself. On a phone that is since nothing of NSH runs there while Lihua is
//! not open, and on a Mac for them to have buttons that leave its windows as they are. NSH hears all the same when one is
//! pressed on a Mac or an iPhone, as if it were its own.

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod apple;

#[cfg(any(target_os = "ios", target_os = "android"))]
use std::time::{Duration, Instant};

use lihua_core::notice::Notice;
#[cfg(any(target_os = "ios", target_os = "android"))]
use lihua_core::{Event, Result, Store};
#[cfg(any(target_os = "ios", target_os = "android"))]
use lihua_sync::portrait;
#[cfg(target_os = "android")]
pub use system::copy;

/// How long a phone may look for faces that it does not know yet.
#[cfg(any(target_os = "ios", target_os = "android"))]
const PATIENCE: Duration = Duration::from_secs(5);

/// Has the system tell of something while Lihua runs, with the `face` of whoever wrote as a PNG.
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub fn show(notice: &Notice, face: Option<&[u8]>) {
    apple::show(notice, face, true, None);
}

#[cfg(target_os = "android")]
pub fn show(notice: &Notice, face: Option<&[u8]>) {
    let phrases = crate::OPEN.lock().unwrap().as_ref().and_then(|open| open.store.phrases());
    if let Some(phrases) = phrases {
        system::tell(&phrases, std::slice::from_ref(notice), |_| face.map(<[u8]>::to_vec));
    }
}

/// On Windows and Linux NSH does that.
#[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "android")))]
pub fn show(_: &Notice, _: Option<&[u8]>) {}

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
        system::tell(&phrases, &notices, faces(store, PATIENCE));
    }
    system::count(store.unread()?);
    Ok(())
}

/// Has the phone say at its time that something is back which the user had put off. To be called whenever that may have
/// changed while Lihua is not open.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub fn plan(store: &Store) -> Result<()> {
    if let Some(phrases) = store.phrases() {
        system::plan(&store.plan_reminders(&phrases)?, faces(store, Duration::ZERO));
    }
    Ok(())
}

/// Gives the face of whoever something is from, as a PNG. All of them together take no longer than there is `patience`.
#[cfg(any(target_os = "ios", target_os = "android"))]
fn faces(store: &Store, patience: Duration) -> impl Fn(&Notice) -> Option<Vec<u8>> {
    let until = Instant::now() + patience;
    move |notice| {
        let left = until.saturating_duration_since(Instant::now());
        // Android does not cut it to a shape.
        portrait(store, notice.sender.as_ref()?, cfg!(target_os = "android"), left).ok().flatten()
    }
}

/// Takes that back, now that Lihua is open and says it itself.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub fn stop(store: &Store) {
    if cfg!(target_os = "ios") {
        // What has come due until now was said.
        let _ = store.due_reminders();
    }
    system::plan(&[], |_| None);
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

    use super::apple::show;

    pub fn tell(_: &Phrases, notices: &[Notice], face: impl Fn(&Notice) -> Option<Vec<u8>>) {
        // What matters most comes last, so that it lies on top. Only that lights the screen and is heard.
        for (place, notice) in notices.iter().enumerate().rev() {
            show(notice, face(notice).as_deref(), place == 0, None);
        }
    }

    /// Has iOS say each at its time, and nothing else.
    pub fn plan(reminders: &[Notice], face: impl Fn(&Notice) -> Option<Vec<u8>>) {
        UNUserNotificationCenter::currentNotificationCenter().removeAllPendingNotificationRequests();
        for reminder in reminders {
            show(reminder, face(reminder).as_deref(), true, Some(reminder.at));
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
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use lihua_core::notice::{Notice, Phrases, Span};
    use nsh::jni::objects::JValue;
    use serde_json::json;

    use crate::java;

    const CLASS: &str = "Notices";

    pub fn tell(phrases: &Phrases, notices: &[Notice], face: impl Fn(&Notice) -> Option<Vec<u8>>) {
        if notices.is_empty() {
            return;
        }
        let with_face = |notice| {
            let mut told = json!(notice);
            told["face"] = json!(face(notice).map(|face| STANDARD.encode(face)));
            told
        };
        let notices = json!(notices.iter().map(with_face).collect::<Vec<_>>()).to_string();
        java::ask(CLASS, |env, class, app| {
            let (channel, notices) = (env.new_string(&phrases.mail)?, env.new_string(notices)?);
            let takes = "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)V";
            let given = [JValue::Object(app), JValue::Object(&channel), JValue::Object(&notices)];
            env.call_static_method(class, "show", takes, &given)?.v()
        });
    }

    /// Has Android wake Lihua when the first is due, and not at another time.
    pub fn plan(reminders: &[Notice], _: impl Fn(&Notice) -> Option<Vec<u8>>) {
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

    pub fn copy(text: &str) {
        java::ask(CLASS, |env, class, app| {
            let text = env.new_string(text)?;
            let takes = "(Landroid/content/Context;Ljava/lang/String;)V";
            env.call_static_method(class, "copy", takes, &[JValue::Object(app), JValue::Object(&text)])?.v()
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
