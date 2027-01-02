//! Lets the server of the user's mail call this phone when there is something to tell. Then a visit follows at once, and
//! nobody has to wait for the next one that the phone allows. Only on Android so far, by way of Google's services, for
//! which a call is all there is to see.

use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use lihua_sync::protocol;
use nsh::jni::objects::{JString, JValue};

use crate::java;

/// Whether the server knows how to call.
#[derive(Clone, Default)]
pub struct Bell(Arc<AtomicBool>);

impl Bell {
    /// Tells the server, unless it knows or there is none. To be called whenever somebody comes to Lihua, since there may
    /// have been no network before.
    pub fn hang(&self, store: &Path) {
        let (Bell(hangs), store) = (self.clone(), store.to_owned());
        if !hangs.swap(true, Ordering::Relaxed) {
            thread::spawn(move || {
                let hung = lihua_sync::hang(&store, |key| Some(protocol::Bell::Web(at_google(key)?)));
                hangs.store(hung.unwrap_or(false), Ordering::Relaxed);
            });
        }
    }
}

/// The address of a bell that only whoever has the other half of this key can ring.
fn at_google(key: &str) -> Option<String> {
    let id = java::ask("Bell", |env, class, app| {
        let key = env.new_string(key)?;
        let hang = "(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;";
        let id = env.call_static_method(class, "hang", hang, &[JValue::Object(app), JValue::Object(&key)])?.l()?;
        if id.is_null() { Ok(None) } else { Ok(Some(String::from(env.get_string(&JString::from(id))?))) }
    });
    id.flatten().map(|id| format!("https://fcm.googleapis.com/fcm/send/{id}"))
}
