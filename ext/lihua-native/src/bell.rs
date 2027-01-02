//! Lets the server of the user's mail call this phone when there is something to tell, so that nobody has to wait for the
//! next visit that the phone allows. All of a phone's apps are called by way of whoever makes its system, for whom there is
//! nothing to see but that it was called. An Android phone visits the server then. An iPhone runs the program in
//! `crates/lihua-notices` in the place of Lihua, which asks the server what there is to say.

use std::{sync::Mutex, thread};

use crate::visits;
#[cfg(target_os = "ios")]
pub use system::registered;

/// Sees to it that the server can call, if there is one. To be called whenever somebody comes to Lihua: there may have been
/// no network before, and the server may have lost the bell that it knew.
pub fn hang() {
    static ONE: Mutex<()> = Mutex::new(());
    // Without one Lihua looks for mail as often as the phone allows.
    thread::spawn(|| {
        let _one = ONE.lock();
        let _ = system::hang(visits::own());
    });
}

#[cfg(target_os = "ios")]
mod system {
    use std::sync::Mutex;

    use lihua_core::{Store, store::Link};
    use lihua_notices::Source;
    use lihua_sync::{Result, protocol::Bell};

    /// What Apple knows this iPhone by, once it has said so since Lihua was started.
    static PHONE: Mutex<Option<String>> = Mutex::new(None);

    pub fn registered(phone: String) {
        *PHONE.lock().unwrap() = Some(phone);
        super::hang();
    }

    pub fn hang(store: Option<Store>) -> Result<()> {
        let linked = store.and_then(|store| Some((store.followed().ok()??, store.phrases()?, store)));
        let Some((Link { server, token, .. }, phrases, store)) = linked else {
            Source::forget();
            return Ok(());
        };
        // It would say nothing without that.
        Source { server, token, phrases }.leave().map_err(lihua_core::Error::from)?;
        let phone = PHONE.lock().unwrap().clone();
        phone.map_or(Ok(()), |phone| lihua_sync::hang(store.dir(), &Bell::Apple(phone)))
    }
}

#[cfg(target_os = "android")]
mod system {
    use lihua_core::Store;
    use lihua_sync::{
        Result,
        protocol::{Bell, Ringer},
    };
    use nsh::jni::objects::{JString, JValue};

    use crate::java;

    pub fn hang(store: Option<Store>) -> Result<()> {
        let Some(store) = store else { return Ok(()) };
        // Google may have given up the one that the server knew.
        if let Ringer { key, hangs: false } = lihua_sync::ringer(store.dir())?
            && let Some(bell) = at_google(&key)
        {
            lihua_sync::hang(store.dir(), &Bell::Web(bell))?;
        }
        Ok(())
    }

    /// The address of a new bell, which only whoever has the other half of this key can ring.
    fn at_google(key: &str) -> Option<String> {
        let id = java::ask("Bell", |env, class, app| {
            let key = env.new_string(key)?;
            let hang = "(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;";
            let id = env.call_static_method(class, "hang", hang, &[JValue::Object(app), JValue::Object(&key)])?.l()?;
            if id.is_null() { Ok(None) } else { Ok(Some(String::from(env.get_string(&JString::from(id))?))) }
        });
        id.flatten().map(|id| format!("https://fcm.googleapis.com/fcm/send/{id}"))
    }
}
