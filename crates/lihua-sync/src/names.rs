//! What this machine is called, and whoever uses it.

/// What this machine is called, for the user to know it by.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub fn device() -> String {
    // Hardly any Linux computer has another name than the one on the network.
    whoami::devicename().or_else(|_| whoami::hostname()).unwrap_or_default()
}

/// "iPhone", unless Apple allows the app to know the name that the user gave it.
#[cfg(target_os = "ios")]
pub fn device() -> String {
    dispatch2::run_on_main(|main| objc2_ui_kit::UIDevice::currentDevice(main).name().to_string())
}

/// The name in its settings: the user's own, or the one that the phone is sold under. Its model is often a code that
/// nobody knows, such as "24129PN74C".
#[cfg(target_os = "android")]
pub fn device() -> String {
    let name: Option<String> = lihua_core::android::ask(|env, app| {
        let settings = env.call_method(app, "getContentResolver", "()Landroid/content/ContentResolver;", &[])?.l()?;
        let which = env.new_string("device_name")?;
        let of = "(Landroid/content/ContentResolver;Ljava/lang/String;)Ljava/lang/String;";
        let asked = [(&settings).into(), (&which).into()];
        let mut name = env.call_static_method("android/provider/Settings$Global", "getString", of, &asked)?.l()?;
        if name.is_null() {
            name = env.get_static_field("android/os/Build", "MODEL", "Ljava/lang/String;")?.l()?;
        }
        Ok(env.get_string(&name.into())?.into())
    });
    name.unwrap_or_default()
}

/// What the user of this machine is called, to go under their letters.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub fn user() -> String {
    whoami::realname().unwrap_or_default()
}

/// No app on a phone is told.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub fn user() -> String {
    String::new()
}
