//! Lihua's notifications on a Mac and an iPhone. The app shows them by this, and so does what an iPhone runs in its place
//! when a server has called (`main.rs`).

#![cfg(target_vendor = "apple")]

#[cfg(target_os = "ios")]
mod phone;

use std::{
    ptr::NonNull,
    sync::{Mutex, mpsc},
};

use block2::RcBlock;
use lihua_core::{
    Way,
    notice::{Button, Notice},
    now,
};
use objc2::{
    rc::{Retained, autoreleasepool},
    runtime::ProtocolObject,
};
use objc2_foundation::{NSArray, NSBundle, NSDictionary, NSMutableCopying, NSNumber, NSSet, NSString, ns_string};
use objc2_user_notifications::{
    UNMutableNotificationContent, UNNotificationAction, UNNotificationActionOptions, UNNotificationCategory,
    UNNotificationCategoryOptions, UNNotificationContent, UNNotificationInterruptionLevel, UNNotificationRequest,
    UNNotificationSound, UNTimeIntervalNotificationTrigger, UNUserNotificationCenter,
};
#[cfg(target_os = "ios")]
pub use phone::{Lying, Said, Source, lying, note, take, time, told};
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
        // By this NSH knows its own.
        let own = NSDictionary::from_slices(&[ns_string!("nsh")], &[&*NSNumber::new_bool(true)]);
        // SAFETY: a string and a number are what such a dictionary may hold.
        unsafe { content.setUserInfo(own.cast_unchecked()) };
        let content = fill(content, notice, face, loud);
        let then = at.map(|at| {
            // It takes no time that is over.
            let seconds = ((at - now()) as f64 / 1000.0).max(1.0);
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

/// Makes a notification say what there is to tell. One that is not `loud` neither lights the screen nor is heard.
pub fn fill(
    content: Retained<UNMutableNotificationContent>,
    notice: &Notice,
    face: Option<&[u8]>,
    loud: bool,
) -> Retained<UNNotificationContent> {
    content.setTitle(&NSString::from_str(&notice.title));
    content.setSubtitle(&NSString::from_str(&notice.subject));
    content.setBody(&NSString::from_str(&notice.text));
    // By this a program knows what the other has told. What is back came long ago.
    let at = NSNumber::new_i64(if notice.back { 0 } else { notice.at });
    let info = content.userInfo().mutableCopy();
    // SAFETY: a string and a number are what such a dictionary may hold.
    unsafe {
        info.setObject_forKey(&at, ProtocolObject::from_ref(ns_string!("at")));
        content.setUserInfo(&info);
    }
    content.setSound(loud.then(UNNotificationSound::defaultSound).as_deref());
    if !loud {
        content.setInterruptionLevel(UNNotificationInterruptionLevel::Passive);
    }
    if !notice.buttons.is_empty() {
        let center = UNUserNotificationCenter::currentNotificationCenter();
        content.setCategoryIdentifier(&offer(&center, &notice.buttons));
    }
    let with_face = face.and_then(|face| with_face(&content, notice, face));
    with_face.unwrap_or_else(|| Retained::into_super(content))
}

/// Has their face beside it. macOS takes a file, and moves it to where it has its own.
#[cfg(target_os = "macos")]
fn with_face(
    content: &UNMutableNotificationContent,
    _: &Notice,
    face: &[u8],
) -> Option<Retained<UNNotificationContent>> {
    use objc2_foundation::{NSCopying, NSURL};
    use objc2_user_notifications::UNNotificationAttachment;

    let file = std::env::temp_dir().join(lihua_core::ids::fresh("face")).with_extension("png");
    std::fs::write(&file, face).ok()?;
    let url = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
    // SAFETY: no options are none of a wrong type.
    let picture =
        unsafe { UNNotificationAttachment::attachmentWithIdentifier_URL_options_error(ns_string!("face"), &url, None) };
    content.setAttachments(&NSArray::from_retained_slice(&[picture.ok()?]));
    Some(content.copy())
}

/// Makes it a message from them, so that their face stands in the place of Lihua's icon, which is at its corner then. iOS
/// leaves the face out if Apple has not allowed that to Lihua.
#[cfg(target_os = "ios")]
fn with_face(
    content: &UNMutableNotificationContent,
    Notice { id, title, subject, text, sender, .. }: &Notice,
    face: &[u8],
) -> Option<Retained<UNNotificationContent>> {
    use objc2::{AllocAnyThread, msg_send};
    use objc2_foundation::{NSData, NSError};
    use objc2_intents::{
        INImage, INOutgoingMessageType, INPerson, INPersonHandle, INPersonHandleType, INSendMessageIntent,
        INSpeakableString,
    };

    let address = NSString::from_str(&sender.as_ref()?.address);
    let [id, title, subject, text] = [id, title, subject, text].map(|it| NSString::from_str(it));
    // SAFETY: each takes what it gets here, and a message is one of the things that a notification can be made of.
    let message: Result<_, Retained<NSError>> = unsafe {
        let person = |address, name, face, is_user| {
            let handle =
                INPersonHandle::initWithValue_type(INPersonHandle::alloc(), address, INPersonHandleType::EmailAddress);
            INPerson::initWithPersonHandle_nameComponents_displayName_image_contactIdentifier_customIdentifier_isMe(
                INPerson::alloc(),
                &handle,
                None,
                name,
                face,
                None,
                None,
                is_user,
            )
        };
        let face = INImage::imageWithImageData(&NSData::with_bytes(face));
        let sender = person(Some(&address), Some(&title), Some(&*face), false);
        // What the letter is called has no place in a message, but the name of a group has, and that takes two.
        let group = INSpeakableString::initWithSpokenPhrase(INSpeakableString::alloc(), &subject);
        let all = NSArray::from_retained_slice(&[person(None, None, None, true), sender.clone()]);
        let sent = INSendMessageIntent::initWithRecipients_outgoingMessageType_content_speakableGroupName_conversationIdentifier_serviceName_sender_attachments(
            INSendMessageIntent::alloc(),
            Some(&all),
            INOutgoingMessageType::OutgoingMessageText,
            Some(&text),
            Some(&group),
            Some(&id),
            None,
            Some(&sender),
            None,
        );
        msg_send![content, contentByUpdatingWithProvider: &*sent, error: _]
    };
    message.ok()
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
    let actions = buttons.iter().map(|Button { id, label, front, sends }| {
        let mut how = UNNotificationActionOptions::empty();
        // An iPhone lets nobody copy who is not in front.
        let front = *front || cfg!(target_os = "ios") && *id == Way::Copy.to_string();
        how.set(UNNotificationActionOptions::Foreground, front);
        how.set(UNNotificationActionOptions::AuthenticationRequired, *sends);
        let (id, label) = (NSString::from_str(id), NSString::from_str(label));
        UNNotificationAction::actionWithIdentifier_title_options(&id, &label, how)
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
