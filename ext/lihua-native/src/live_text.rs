//! On a Mac the text in a picture can be selected: WebKit looks for some as soon
//! as the pointer rests on one. Whether the system can do that, it asks a service
//! of the system's, anew for each page, and all of the app stands still until the
//! answer is here. Where that service has to start first on a busy machine, it
//! took half a minute. So here it is asked once, away from the main thread, and
//! whoever asks again hears what it said.

use std::{
    ffi::{c_char, c_int, c_void},
    mem::transmute,
    sync::{
        Once,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
    thread,
};

use objc2::{
    rc::autoreleasepool,
    runtime::{AnyClass, Imp, Sel},
    sel,
};

type Asked = extern "C-unwind" fn(&AnyClass, Sel) -> usize;

/// What the system can find in a picture. Nothing, until it has said so.
static FINDS: AtomicUsize = AtomicUsize::new(0);

extern "C-unwind" fn known(_: &AnyClass, _: Sel) -> usize {
    FINDS.load(Relaxed)
}

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
}

pub fn ask_once() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        thread::spawn(|| autoreleasepool(|_| ask()));
    });
}

fn ask() {
    const NOW: c_int = 2;
    let question = sel!(supportedAnalysisTypes);
    // SAFETY: this is where WebKit has the class from, and the method takes nothing and returns a set of flags as
    // wide as a pointer. Where a later system has no such class or method, all stays as it is.
    unsafe {
        dlopen(c"/System/Library/PrivateFrameworks/VisionKitCore.framework/VisionKitCore".as_ptr(), NOW);
        let Some(class) = AnyClass::get(c"VKCImageAnalyzer") else { return };
        let Some(method) = class.class_method(question) else { return };
        let ask = transmute::<Imp, Asked>(method.set_implementation(transmute::<Asked, Imp>(known)));
        FINDS.store(ask(class, question), Relaxed);
    }
}
