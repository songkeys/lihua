//! What Android tells an app only by way of Java.

use jni::{JNIEnv, JavaVM, errors::Result, objects::JObject};

/// Asks the app's `android.content.Context` for something, or whatever that leads to. `None` when Java says no.
pub fn ask<T>(question: impl FnOnce(&mut JNIEnv, &JObject) -> Result<T>) -> Option<T> {
    let android = ndk_context::android_context();
    // SAFETY: the shell that the app runs in puts both there before any of the app's own code runs, and they stay.
    let (java, app) = unsafe { (JavaVM::from_raw(android.vm().cast()), JObject::from_raw(android.context().cast())) };
    let java = java.ok()?;
    let mut env = java.attach_current_thread().ok()?;
    // What Java hands out is let go of at the end: a thread may live long and never go back to Java.
    let answer = env.with_local_frame(16, |env| question(env, &app));
    if answer.is_err() {
        // The next call would end the app otherwise.
        let _ = env.exception_clear();
    }
    answer.ok()
}
