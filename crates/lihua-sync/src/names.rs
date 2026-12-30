//! What this machine is called, and whoever uses it.

/// What this machine is called, for the user to know it by.
#[cfg(not(target_os = "ios"))]
pub fn device() -> String {
    // Hardly any Linux computer has another name than the one on the network.
    whoami::devicename().or_else(|_| whoami::hostname()).unwrap_or_default()
}

/// "iPhone", unless Apple allows the app to know the name that the user gave it.
#[cfg(target_os = "ios")]
pub fn device() -> String {
    dispatch2::run_on_main(|main| objc2_ui_kit::UIDevice::currentDevice(main).name().to_string())
}

/// What the user of this machine is called, to go under their letters.
#[cfg(not(target_os = "ios"))]
pub fn user() -> String {
    whoami::realname().unwrap_or_default()
}

/// No app is told. The account that all apps run under is called "Mobile User".
#[cfg(target_os = "ios")]
pub fn user() -> String {
    String::new()
}
