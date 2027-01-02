//! Lets the server of the user's mail call this phone when there is something to tell. Then a visit follows at once, and
//! nobody has to wait for the next one that the phone allows. Only on Android so far, by way of Google's services, for
//! which a call is all there is to see.

use std::{path::Path, thread};

use lihua_sync::protocol::Bell;
use nsh::jni::objects::{JString, JValue};

use crate::java;

/// Sees to it that the server can call, if there is one. To be called whenever somebody comes to Lihua: there may have been
/// no network before, and Google may have given up the bell that the server knows.
pub fn hang(store: &Path) {
    let store = store.to_owned();
    // Without one Lihua looks for mail as often as the phone allows.
    thread::spawn(move || _ = lihua_sync::hang(&store, |key| at_google(key).map(Bell::Web)));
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
