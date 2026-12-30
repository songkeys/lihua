//! An iPhone stops an app a few seconds after the user has left it, whatever it is doing, and a letter that was just sent
//! would stay here. So Lihua asks for time. For a moment it goes on as before, since many who leave are back at once.
//! Then it finishes, as when it is closed on a computer. Whoever comes back later finds it beginning anew: no connection
//! would have lasted.

use std::{cell::Cell, ptr::NonNull, rc::Rc, sync::mpsc, thread, time::Duration};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::MainThreadMarker;
use objc2_foundation::{NSNotification, NSNotificationCenter, ns_string};
use objc2_ui_kit::{
    UIApplication, UIApplicationDidEnterBackgroundNotification, UIApplicationWillEnterForegroundNotification,
    UIBackgroundTaskIdentifier, UIBackgroundTaskInvalid,
};

/// iOS gives half a minute for all of it.
const MOMENT: Duration = Duration::from_secs(15);

enum Went {
    /// With the time that iOS has given.
    Away(UIBackgroundTaskIdentifier),
    Here,
}

/// To be called once, before the app runs.
pub fn watch() {
    let (tell, told) = mpsc::channel();
    let also_tell = tell.clone();
    let away = RcBlock::new(move |_: NonNull<NSNotification>| _ = tell.send(Went::Away(ask_for_time())));
    let here = RcBlock::new(move |_: NonNull<NSNotification>| _ = also_tell.send(Went::Here));
    let center = NSNotificationCenter::defaultCenter();
    // SAFETY: the names are constants of UIKit, which calls the blocks on the main thread. There the center keeps them
    // for as long as the app runs.
    unsafe {
        center.addObserverForName_object_queue_usingBlock(
            Some(UIApplicationDidEnterBackgroundNotification),
            None,
            None,
            &away,
        );
        center.addObserverForName_object_queue_usingBlock(
            Some(UIApplicationWillEnterForegroundNotification),
            None,
            None,
            &here,
        );
    }
    thread::spawn(move || {
        while let Ok(went) = told.recv() {
            let Went::Away(time) = went else {
                crate::go_on();
                continue;
            };
            if told.recv_timeout(MOMENT).is_err() {
                crate::finish();
            }
            DispatchQueue::main().exec_async(move || give_back(time));
        }
    });
}

fn ask_for_time() -> UIBackgroundTaskIdentifier {
    let app = UIApplication::sharedApplication(MainThreadMarker::new().expect("UIKit tells on the main thread"));
    // SAFETY: a constant of UIKit.
    let time = Rc::new(Cell::new(unsafe { UIBackgroundTaskInvalid }));
    // iOS ends an app that does not give it back in time.
    let up = RcBlock::new({
        let time = time.clone();
        move || give_back(time.get())
    });
    time.set(app.beginBackgroundTaskWithName_expirationHandler(Some(ns_string!("mail")), Some(&up)));
    time.get()
}

fn give_back(time: UIBackgroundTaskIdentifier) {
    UIApplication::sharedApplication(MainThreadMarker::new().expect("on the main thread")).endBackgroundTask(time);
}
