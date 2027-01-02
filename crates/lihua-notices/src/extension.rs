use std::{
    ffi::{c_char, c_int},
    ptr::NonNull,
    sync::mpsc,
    thread,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use block2::{DynBlock, RcBlock};
use lihua_core::notice::{Asked, Told};
use lihua_notices::{Source, fill, lying, note, take, time};
use objc2::{
    ClassType, define_class,
    rc::{Retained, autoreleasepool},
};
use objc2_foundation::{
    NSArray, NSData, NSError, NSMutableCopying, NSMutableURLRequest, NSNumber, NSString, NSURL, NSURLResponse,
    NSURLSession, ns_string,
};
use objc2_user_notifications::{
    UNMutableNotificationContent, UNNotificationContent, UNNotificationRequest, UNNotificationServiceExtension,
    UNUserNotificationCenter,
};

/// How long the server may take to answer, in seconds. After half a minute iOS shows the call as it came.
const ANSWER: f64 = 20.0;

define_class!(
    // SAFETY: the superclass asks nothing of those that are made from it, and this has nothing to let go of.
    #[unsafe(super(UNNotificationServiceExtension))]
    #[name = "Notices"]
    struct Notices;

    impl Notices {
        #[unsafe(method(didReceiveNotificationRequest:withContentHandler:))]
        fn receive(&self, request: &UNNotificationRequest, show: &DynBlock<dyn Fn(NonNull<UNNotificationContent>)>) {
            let call = Call(request.content().mutableCopy(), show.copy());
            // Another may come while this one waits for the server.
            thread::spawn(move || call.answer());
        }
    }
);

/// A notification as it came, and what shows the one that is to stand in its place.
struct Call(Retained<UNMutableNotificationContent>, RcBlock<dyn Fn(NonNull<UNNotificationContent>)>);

// SAFETY: iOS takes the answer on whichever thread, and nobody else has the content.
unsafe impl Send for Call {}

impl Call {
    fn answer(self) {
        let Call(content, show) = self;
        autoreleasepool(|_| {
            let told = match Source::read() {
                Some(source) => tell(content, source),
                // Lihua has not left it yet, or nobody has unlocked this iPhone since it was started.
                None => Retained::into_super(content),
            };
            show.call((NonNull::from(&*told),));
        });
    }
}

/// Makes a call say what it is about, or only that there is mail if the server does not answer.
fn tell(content: Retained<UNMutableNotificationContent>, source: Source) -> Retained<UNNotificationContent> {
    let id = content.userInfo().objectForKey(ns_string!("id")).and_then(|id| id.downcast::<NSString>().ok());
    let id = id.map(|id| id.to_string()).unwrap_or_default();
    let asked = Asked { id, phrases: source.phrases, lying: lying().into_iter().map(|one| one.id).collect() };
    let Some(Told { mut notice, change, when, face, over, unread }) = ask(&source.server, &source.token, &asked) else {
        content.setTitle(&NSString::from_str(&asked.phrases.mail));
        content.setBody(ns_string!(""));
        return Retained::into_super(content);
    };
    let Asked { id, phrases, .. } = asked;
    if let Some(when) = when {
        notice.text = notice.text.replace("%{time}", &time(&phrases.locale, when));
    }
    if notice.back {
        // The iPhone may be about to say so by itself.
        let center = UNUserNotificationCenter::currentNotificationCenter();
        let ids = NSArray::from_retained_slice(&[NSString::from_str(&id)]);
        center.removePendingNotificationRequestsWithIdentifiers(&ids);
    }
    let (ours, over): (Vec<_>, Vec<_>) = over.into_iter().partition(|one| *one == id);
    take(&over);
    // It does not say when they are gone, but answers only then. Meanwhile the iPhone may have said itself that something is
    // back, and so may Lihua have told of a letter, in the moment after it was left.
    let was_said = lying().iter().any(|one| one.id == id && (notice.back || one.at >= Some(notice.at)));
    let loud = content.sound().is_some() && ours.is_empty() && !was_said;
    note(&notice, change);
    content.setBadge(Some(&NSNumber::new_u32(unread)));
    let face = face.and_then(|face| STANDARD.decode(face).ok());
    fill(content, &notice, face.as_deref(), loud)
}

/// Asks the server what it has called for.
fn ask(server: &str, token: &str, asked: &Asked) -> Option<Told> {
    let url = NSURL::URLWithString(&NSString::from_str(&format!("{server}v1/notices")))?;
    let request = NSMutableURLRequest::requestWithURL(&url);
    request.setHTTPMethod(ns_string!("POST"));
    request.setHTTPBody(Some(&NSData::with_bytes(&serde_json::to_vec(asked).ok()?)));
    request.setTimeoutInterval(ANSWER);
    let signed = NSString::from_str(&format!("Bearer {token}"));
    request.setValue_forHTTPHeaderField(Some(&signed), ns_string!("Authorization"));
    request.setValue_forHTTPHeaderField(Some(ns_string!("application/json")), ns_string!("Content-Type"));
    let (tell, told) = mpsc::channel();
    let then = RcBlock::new(move |answer: *mut NSData, _: *mut NSURLResponse, _: *mut NSError| {
        // SAFETY: iOS keeps it for as long as this runs, and there is none if nobody has answered.
        let _ = tell.send(unsafe { answer.as_ref() }.map(NSData::to_vec));
    });
    // SAFETY: what the block holds may go to another thread.
    let task = unsafe { NSURLSession::sharedSession().dataTaskWithRequest_completionHandler(&request, &then) };
    task.resume();
    // A server that does not let this iPhone in says something else.
    serde_json::from_slice(&told.recv().ok()??).ok()
}

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {
    fn NSExtensionMain(count: c_int, given: *mut *mut c_char) -> c_int;
}

#[unsafe(no_mangle)]
extern "C" fn main(count: c_int, given: *mut *mut c_char) -> c_int {
    // iOS looks for it by its name.
    Notices::class();
    // SAFETY: it gets what this has got.
    unsafe { NSExtensionMain(count, given) }
}
