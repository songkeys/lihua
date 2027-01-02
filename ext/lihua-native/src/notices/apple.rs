//! What a Mac and an iPhone show alike.

use std::{
    fs,
    ptr::NonNull,
    sync::{Mutex, mpsc},
};

use block2::RcBlock;
use lihua_core::{
    ids,
    notice::{Button, Notice},
};
use objc2::rc::{Retained, autoreleasepool};
use objc2_foundation::{NSArray, NSBundle, NSDictionary, NSNumber, NSSet, NSString, NSURL, ns_string};
use objc2_user_notifications::{
    UNMutableNotificationContent, UNNotificationAction, UNNotificationActionOptions, UNNotificationAttachment,
    UNNotificationCategory, UNNotificationCategoryOptions, UNNotificationInterruptionLevel, UNNotificationRequest,
    UNNotificationSound, UNTimeIntervalNotificationTrigger, UNUserNotificationCenter,
};
use serde_json::json;

/// Shows one now, or `at` some time, with the `face` of whoever wrote as a PNG.
pub fn show(notice: &Notice, face: Option<&[u8]>, loud: bool, at: Option<i64>) {
    // The system ends a program that asks for it and is no app, as one that runs tests.
    if NSBundle::mainBundle().bundleIdentifier().is_none() {
        return;
    }
    let center = UNUserNotificationCenter::currentNotificationCenter();
    autoreleasepool(|_| {
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&notice.title));
        content.setSubtitle(&NSString::from_str(&notice.subject));
        content.setBody(&NSString::from_str(&notice.text));
        if loud {
            content.setSound(Some(&UNNotificationSound::defaultSound()));
        } else {
            content.setInterruptionLevel(UNNotificationInterruptionLevel::Passive);
        }
        // By this NSH knows its own.
        let own = NSDictionary::from_slices(&[ns_string!("nsh")], &[&*NSNumber::new_bool(true)]);
        // SAFETY: a string and a number are what such a dictionary may hold.
        unsafe { content.setUserInfo(own.cast_unchecked()) };
        if !notice.buttons.is_empty() {
            content.setCategoryIdentifier(&offer(&center, &notice.buttons));
        }
        if let Some(face) = face {
            add(&content, face);
        }
        let then = at.map(|at| {
            // It takes no time that is over.
            let seconds = ((at - lihua_core::now()) as f64 / 1000.0).max(1.0);
            UNTimeIntervalNotificationTrigger::triggerWithTimeInterval_repeats(seconds, false)
        });
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(&notice.id),
            &content,
            then.as_deref().map(AsRef::as_ref),
        );
        center.addNotificationRequest_withCompletionHandler(&request, None);
    });
}

/// Has their face beside it. The system takes a file, and moves it to where it has its own.
fn add(content: &UNMutableNotificationContent, face: &[u8]) {
    let file = std::env::temp_dir().join(ids::fresh("face")).with_extension("png");
    if fs::write(&file, face).is_err() {
        return;
    }
    let url = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
    // SAFETY: no options are none of a wrong type.
    let picture =
        unsafe { UNNotificationAttachment::attachmentWithIdentifier_URL_options_error(ns_string!("face"), &url, None) };
    if let Ok(picture) = picture {
        content.setAttachments(&NSArray::from_retained_slice(&[picture]));
    }
}

/// Has the system know these buttons, and gives the name that it knows them by. It has one list of all that an app may
/// offer, which is read and written as a whole.
fn offer(center: &UNUserNotificationCenter, buttons: &[Button]) -> Retained<NSString> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _alone = ONE_AT_A_TIME.lock().unwrap();
    let name = NSString::from_str(&format!("lihua:{}", json!(buttons)));
    let mut all = offered(center);
    if all.iter().any(|one| *one.identifier() == *name) {
        return name;
    }
    let actions = buttons.iter().map(|Button { id, label, front }| {
        let how = if *front { UNNotificationActionOptions::Foreground } else { UNNotificationActionOptions::empty() };
        UNNotificationAction::actionWithIdentifier_title_options(
            &NSString::from_str(id),
            &NSString::from_str(label),
            how,
        )
    });
    all.push(UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
        &name,
        &NSArray::from_retained_slice(&actions.collect::<Vec<_>>()),
        &NSArray::new(),
        UNNotificationCategoryOptions::empty(),
    ));
    center.setNotificationCategories(&NSSet::from_retained_slice(&all));
    // It does not say when it has them, but answers only then.
    offered(center);
    name
}

fn offered(center: &UNUserNotificationCenter) -> Vec<Retained<UNNotificationCategory>> {
    let (tell, told) = mpsc::channel();
    let then = RcBlock::new(move |all: NonNull<NSSet<UNNotificationCategory>>| {
        // SAFETY: the system keeps it for as long as this runs.
        let _ = tell.send(unsafe { all.as_ref() }.to_vec());
    });
    center.getNotificationCategoriesWithCompletionHandler(&then);
    told.recv().unwrap_or_default()
}
