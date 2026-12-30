//! Notifications with a line that stands out. NSH has only a title and a text for them, so on a Mac they are made here
//! until it has more. It hears that one is pressed, and takes it away again, as if it were its own.

#[cfg(target_os = "macos")]
pub fn show(id: &str, title: &str, subtitle: &str, body: &str) {
    use objc2::rc::autoreleasepool;
    use objc2_foundation::{NSBundle, NSDictionary, NSNumber, NSString, ns_string};
    use objc2_user_notifications::{
        UNMutableNotificationContent, UNNotificationRequest, UNNotificationSound, UNUserNotificationCenter,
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
        content.setSound(Some(&UNNotificationSound::defaultSound()));
        // By this NSH knows its own.
        let own = NSDictionary::from_slices(&[ns_string!("nsh")], &[&*NSNumber::new_bool(true)]);
        // SAFETY: a string and a number are what such a dictionary may hold.
        unsafe { content.setUserInfo(own.cast_unchecked()) };
        let request =
            UNNotificationRequest::requestWithIdentifier_content_trigger(&NSString::from_str(id), &content, None);
        UNUserNotificationCenter::currentNotificationCenter()
            .addNotificationRequest_withCompletionHandler(&request, None);
    });
}

#[cfg(not(target_os = "macos"))]
pub fn show(_: &str, _: &str, _: &str, _: &str) {}
