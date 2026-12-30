//! The Java that Lihua has for Android. It is in `android/`, and `build.rs` compiles it.

use nsh::jni::{
    JNIEnv,
    errors::Result,
    objects::{JClass, JObject, JValue},
};

/// Asks one of its classes for something, with the app's `android.content.Context` at hand. `None` when Java says no.
pub fn ask<T>(class: &str, question: impl FnOnce(&mut JNIEnv, &JClass, &JObject) -> Result<T>) -> Option<T> {
    lihua_core::android::ask(|env, app| {
        // By themselves threads that Java did not start only find what belongs to Android.
        let classes = env.call_method(app, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?.l()?;
        let name = env.new_string(format!("io.github.songkeys.lihua.{class}"))?;
        let find = "(Ljava/lang/String;)Ljava/lang/Class;";
        let class = env.call_method(&classes, "loadClass", find, &[JValue::Object(&name)])?.l()?;
        question(env, &class.into(), app)
    })
}
