//! Notifications that Lihua has the system show by itself. On a phone that is since nothing of NSH runs there while Lihua is
//! not open, and on a Mac for them to have buttons that leave its windows as they are. NSH hears all the same when one is
//! pressed on a Mac or an iPhone, as if it were its own.

#[cfg(any(target_os = "ios", target_os = "android"))]
use std::time::{Duration, Instant};

#[cfg(any(target_os = "ios", target_os = "android"))]
use lihua_core::Event;
use lihua_core::{Result, Store, notice::Notice};
#[cfg(any(target_os = "ios", target_os = "android"))]
use lihua_sync::portrait;
#[cfg(target_os = "android")]
pub use system::copy;

/// Has the system tell of something while Lihua runs, with the `face` of whoever wrote as a PNG.
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub fn show(notice: &Notice, face: Option<&[u8]>) {
    lihua_notices::show(notice, face, true, None);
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

/// Tells of what has happened and has come due while Lihua is not open, and takes away what is no news any more. For as
/// long as there is `patience` it looks for faces that it does not know yet.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub fn tell(store: &Store, events: &[Event], patience: Duration) -> Result<()> {
    let waits = waits();
    tidy(|id| waits(store, id));
    if let Some(phrases) = store.phrases() {
        let mut notices = store.due_reminders()?;
        if cfg!(target_os = "ios") {
            // It has said these itself.
            notices.clear();
        }
        notices.extend(store.notices(events, &phrases, |span| system::time(&phrases.locale, span))?);
        #[cfg(target_os = "ios")]
        {
            let told = lihua_notices::told();
            notices.retain(|notice| told.get(&notice.id).is_none_or(|said| said.notice.at < notice.at));
        }
        system::tell(&phrases, &notices, faces(store, patience));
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
pub fn tidy(_: impl Fn(&str) -> Result<bool>) {}

/// Gives whether something that was told still waits for the user.
pub fn waits() -> impl Fn(&Store, &str) -> Result<bool> {
    #[cfg(target_os = "ios")]
    let told = lihua_notices::told();
    move |store, id| {
        // The server says so, and this store has not heard as much.
        #[cfg(target_os = "ios")]
        if let Some(said) = told.get(id)
            && !store.has_reached(said.change)?
        {
            return Ok(true);
        }
        store.still_waits(id)
    }
}

/// Whether this store has heard of something that was told. An iPhone may have asked the server before.
pub fn knows(store: &Store, id: &str) -> Result<bool> {
    #[cfg(target_os = "ios")]
    if let Some(said) = lihua_notices::told().get(id) {
        return store.has_reached(said.change);
    }
    store.knows(id)
}

/// Tells once more of something, since a button of it was pressed and did nothing.
#[cfg(target_os = "ios")]
pub fn again(store: &Store, notice: Notice) {
    if let Some(phrases) = store.phrases() {
        let notice = Notice { text: phrases.undone, ..notice };
        show(&notice, faces(store, Duration::ZERO)(&notice).as_deref());
    }
}

#[cfg(target_os = "ios")]
mod system {
    use lihua_core::notice::{Notice, Phrases};
    use lihua_notices::show;
    pub use lihua_notices::{take, time};
    use objc2::sel;
    use objc2_foundation::NSObjectProtocol;
    use objc2_user_notifications::UNUserNotificationCenter;

    /// What still lies there.
    pub fn lying() -> Vec<String> {
        lihua_notices::lying().into_iter().map(|one| one.id).collect()
    }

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

    /// Shows on the app's icon how much is not read yet.
    pub fn count(unread: u32) {
        let center = UNUserNotificationCenter::currentNotificationCenter();
        // Before iOS 16 that is only possible while Lihua is open, and NSH does it.
        if center.respondsToSelector(sel!(setBadgeCount:withCompletionHandler:)) {
            center.setBadgeCount_withCompletionHandler(unread as isize, None);
        }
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
