//! A phone stops an app soon after the user has left it, whatever it is doing, and a letter that was just sent would stay
//! here. So for a moment Lihua goes on as before, since many who leave are back at once. Then it finishes, as when it is
//! closed on a computer. Whoever comes back later finds it beginning anew: no connection would have lasted.

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};

use crate::visits;

pub enum Went {
    /// With the time that the phone has given, if it does that.
    Away(system::Time),
    Here,
}

/// iOS may start Lihua where nobody sees it, and tells once somebody does. Android starts it only to show it.
static AWAY: AtomicBool = AtomicBool::new(cfg!(target_os = "ios"));

/// Whether nobody sees what the app shows.
pub fn is_away() -> bool {
    AWAY.load(Ordering::Relaxed)
}

/// To be called once, before the app runs.
pub fn watch() {
    let (tell, told) = mpsc::channel();
    system::watch(tell);
    thread::spawn(move || {
        let mut soon = None;
        while let Some(went) = soon.take().or_else(|| told.recv().ok()) {
            AWAY.store(matches!(went, Went::Away(_)), Ordering::Relaxed);
            let Went::Away(time) = went else {
                crate::go_on();
                continue;
            };
            visits::plan();
            soon = told.recv_timeout(system::MOMENT).ok();
            if soon.is_none() {
                crate::finish();
            }
            system::give_back(time);
        }
    });
}

#[cfg(target_os = "ios")]
mod system {
    use std::{cell::Cell, ptr::NonNull, rc::Rc, sync::mpsc::Sender, time::Duration};

    use block2::RcBlock;
    use dispatch2::DispatchQueue;
    use objc2::MainThreadMarker;
    use objc2_foundation::{NSNotification, NSNotificationCenter, ns_string};
    use objc2_ui_kit::{
        UIApplication, UIApplicationDidEnterBackgroundNotification, UIApplicationWillEnterForegroundNotification,
        UIBackgroundTaskIdentifier, UIBackgroundTaskInvalid,
    };

    use super::Went;

    pub type Time = UIBackgroundTaskIdentifier;

    /// iOS gives half a minute for all of it, to an app that asks.
    pub const MOMENT: Duration = Duration::from_secs(15);

    pub fn watch(tell: Sender<Went>) {
        let also_tell = tell.clone();
        let away = RcBlock::new(move |_: NonNull<NSNotification>| _ = tell.send(Went::Away(ask_for_time())));
        let here = RcBlock::new(move |_: NonNull<NSNotification>| _ = also_tell.send(Went::Here));
        let center = NSNotificationCenter::defaultCenter();
        // SAFETY: the names are constants of UIKit, which calls the blocks on the main thread. There the center keeps
        // them for as long as the app runs.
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
    }

    fn ask_for_time() -> Time {
        let app = UIApplication::sharedApplication(MainThreadMarker::new().expect("UIKit tells on the main thread"));
        // SAFETY: a constant of UIKit.
        let time = Rc::new(Cell::new(unsafe { UIBackgroundTaskInvalid }));
        // iOS ends an app that does not give it back in time.
        let up = RcBlock::new({
            let time = time.clone();
            move || end(time.get())
        });
        time.set(app.beginBackgroundTaskWithName_expirationHandler(Some(ns_string!("mail")), Some(&up)));
        time.get()
    }

    pub fn give_back(time: Time) {
        DispatchQueue::main().exec_async(move || end(time));
    }

    fn end(time: Time) {
        UIApplication::sharedApplication(MainThreadMarker::new().expect("on the main thread")).endBackgroundTask(time);
    }
}

#[cfg(target_os = "android")]
mod system {
    use std::{sync::mpsc::Sender, time::Duration};

    use lihua_core::android;
    use nsh::proxy;

    use super::Went;

    pub type Time = ();

    /// Android gives ten seconds to an app that is neither on the screen nor the one that was there last.
    pub const MOMENT: Duration = Duration::from_secs(5);

    pub fn watch(tell: Sender<Went>) {
        let listener = "android.app.Application$ActivityLifecycleCallbacks";
        android::ask(|env, app| {
            let listening = proxy::implement(env, &[listener], move |_, happened, _| {
                let _ = match happened {
                    "onActivityStarted" => tell.send(Went::Here),
                    "onActivityStopped" => tell.send(Went::Away(())),
                    _ => Ok(()),
                };
                Ok(None)
            })?;
            let to = format!("(L{};)V", listener.replace('.', "/"));
            env.call_method(app, "registerActivityLifecycleCallbacks", to, &[listening.as_obj().into()])?;
            // For as long as the app runs.
            std::mem::forget(listening);
            Ok(())
        });
    }

    pub fn give_back((): Time) {}
}
