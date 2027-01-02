//! Has a phone look for new mail while Lihua is not open. The phone says when: an iPhone goes by when and how often one
//! uses an app, and Android does it once in a quarter of an hour at most. So it may be a while before one hears of a
//! letter. What the user has put off until some time does not wait for that.

use std::{
    sync::{Mutex, mpsc},
    time::Duration,
};

use lihua_core::{
    Event, Store, Way,
    store::{self, Whose},
};
use lihua_sync::Machine;

use crate::notices;
#[cfg(target_os = "ios")]
pub use system::expect;

/// iOS gives half a minute.
const LIMIT: Duration = Duration::from_secs(25);
/// How much of that there is for a letter that the user has dealt with before it is here.
#[cfg(target_os = "ios")]
const FIRST: Duration = Duration::from_secs(8);
/// How long to look for faces after that.
const PATIENCE: Duration = Duration::from_secs(5);

/// Has the phone do it from now on, or no more if the user has no mail of their own here. To be called whenever they leave
/// Lihua.
pub fn plan() {
    let own = own();
    system::plan(own.is_some());
    if let Some(store) = own {
        let _ = notices::plan(&store);
    }
}

/// The user's own mail, if they have it here.
pub fn own() -> Option<Store> {
    let Ok(Some((Whose::Own, dir))) = store::find() else { return None };
    Store::open(dir).ok()
}

/// Looks for new mail once, and tells of it.
fn visit(limit: Duration) {
    // One that is asked for while another goes on has something to hand over that the other may not know of.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock();
    let Some(store) = own() else { return };
    let (tell, told) = mpsc::channel();
    let visited = lihua_sync::visit(store.dir(), &Machine::Own, limit, move |event| _ = tell.send(event));
    // As long as Lihua is open it says everything itself.
    if !matches!(visited, Ok(false)) {
        // The next visit goes on where this one had to stop. If something is wrong, Lihua says so once it is open.
        say(&store, &told.try_iter().collect::<Vec<_>>());
    }
}

/// Does what a button of a notification says, for a user who does not see Lihua. If it cannot be done any more, the letter
/// is still where it was.
pub fn deal(id: &str, way: Way) {
    let Some(mut store) = own() else { return };
    #[cfg(target_os = "android")]
    if way == Way::Copy {
        // Another letter may have come after the one with the code.
        let letters = store.messages(id).unwrap_or_default().into_iter().rev();
        if let Some(code) = letters.filter(|it| !it.outgoing).find_map(|it| it.code) {
            notices::copy(&code);
        }
        return;
    }
    // It may be about a letter that only the server has yet, and what is here may ask for something else.
    #[cfg(target_os = "ios")]
    if let Some(said) = lihua_notices::told().remove(id) {
        let is_here = |store: &Store| matches!(store.has_reached(said.change), Ok(true));
        if !is_here(&store) {
            visit(FIRST);
        }
        if !is_here(&store) {
            return notices::again(&store, said.notice);
        }
    }
    let _ = store.deal(id, way);
    system::visit_now();
}

/// Says what has happened and what has come due, and plans the rest.
fn say(store: &Store, events: &[Event]) {
    let _ = notices::tell(store, events, PATIENCE).and_then(|()| notices::plan(store));
}

#[cfg(target_os = "ios")]
mod system {
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2::{AllocAnyThread, rc::autoreleasepool};
    use objc2_background_tasks::{BGAppRefreshTaskRequest, BGTask, BGTaskScheduler};
    use objc2_foundation::{NSDate, NSString, ns_string};

    /// `Cargo.toml` tells iOS of it.
    fn name() -> &'static NSString {
        ns_string!("io.github.songkeys.lihua.mail")
    }

    /// Only to try it: `simctl push` has a simulator fetch in the background, as iOS did before it had tasks.
    fn hear_of_fetches() {
        use std::ffi::c_void;

        use objc2::{
            class, ffi, msg_send,
            rc::Retained,
            runtime::{AnyObject, Imp, Sel},
            sel,
        };
        use objc2_foundation::NSDictionary;

        extern "C-unwind" fn fetch(this: &AnyObject, _: Sel, app: &AnyObject, done: *mut c_void) {
            let nothing = NSDictionary::<NSString, NSString>::new();
            unsafe {
                msg_send![this, application: app, didReceiveRemoteNotification: &*nothing, fetchCompletionHandler: done]
            }
        }
        unsafe {
            let app: Retained<AnyObject> = msg_send![class!(UIApplication), sharedApplication];
            let delegate: Retained<AnyObject> = msg_send![&*app, delegate];
            ffi::class_addMethod(
                std::ptr::from_ref(delegate.class()).cast_mut(),
                sel!(application:performFetchWithCompletionHandler:),
                std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel, &AnyObject, *mut c_void), Imp>(fetch),
                c"v@:@@?".as_ptr(),
            );
            let none: Option<&AnyObject> = None;
            let _: () = msg_send![&*app, setDelegate: none];
            let _: () = msg_send![&*app, setDelegate: &*delegate];
            std::mem::forget(delegate);
        }
    }

    /// Says what iOS is to call. To be called once, before the app runs.
    pub fn expect() {
        // Only to try it in a simulator, which has no background tasks: a silent push does the same there.
        nsh_platform_ios::on_application_event(|event| {
            if let nsh_platform_ios::ApplicationEvent::Launched { .. } = event {
                hear_of_fetches();
            }
            if let nsh_platform_ios::ApplicationEvent::RemoteNotification { completion, .. } = event {
                let completion = nsh_platform_ios::FetchCompletion::clone(completion);
                std::thread::spawn(move || {
                    plan(true);
                    super::visit(super::LIMIT);
                    completion.set_result(nsh_platform_ios::FetchResult::NewData);
                });
            }
        });
        let visit = RcBlock::new(|task: NonNull<BGTask>| {
            plan(true);
            super::visit(super::LIMIT);
            // SAFETY: iOS keeps the task until this has returned.
            unsafe { task.as_ref().setTaskCompletedWithSuccess(true) };
        });
        // SAFETY: without a queue iOS takes one of its own, which is not the main one.
        unsafe {
            BGTaskScheduler::sharedScheduler().registerForTaskWithIdentifier_usingQueue_launchHandler(
                name(),
                None,
                &visit,
            );
        }
    }

    /// It gives an app some seconds that it has woken for a button.
    pub fn visit_now() {
        super::visit(super::LIMIT);
    }

    pub fn plan(wanted: bool) {
        // SAFETY: all of it may be called from any thread.
        autoreleasepool(|_| unsafe {
            let scheduler = BGTaskScheduler::sharedScheduler();
            if !wanted {
                return scheduler.cancelTaskRequestWithIdentifier(name());
            }
            let request = BGAppRefreshTaskRequest::initWithIdentifier(BGAppRefreshTaskRequest::alloc(), name());
            request.setEarliestBeginDate(Some(&NSDate::dateWithTimeIntervalSinceNow(15.0 * 60.0)));
            // The user may have switched it off for Lihua, and a simulator never does it.
            let _ = scheduler.submitTaskRequest_error(&request);
        });
    }
}

/// `android/Visits.java`, `android/Reminders.java` and `android/Buttons.java` are what Android calls.
#[cfg(target_os = "android")]
mod system {
    use std::{mem, sync::Once};

    use nsh::jni::{
        JNIEnv,
        errors::Result,
        objects::{JClass, JObject, JString, JValue},
    };

    use crate::java;

    pub fn plan(wanted: bool) {
        java::ask("Visits", |env, class, app| {
            let given = [JValue::Object(app), JValue::Bool(wanted.into())];
            env.call_static_method(class, "plan", "(Landroid/content/Context;Z)V", &given)?.v()
        });
    }

    /// Has Android do that by itself, as soon as there is a network.
    pub fn visit_now() {
        java::ask("Visits", |env, class, app| {
            env.call_static_method(class, "now", "(Landroid/content/Context;)V", &[JValue::Object(app)])?.v()
        });
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_songkeys_lihua_Visits_visit(mut env: JNIEnv, _: JClass, app: JObject) {
        get_ready(&mut env, &app);
        super::visit(super::LIMIT);
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_songkeys_lihua_Reminders_remind(mut env: JNIEnv, _: JClass, app: JObject) {
        get_ready(&mut env, &app);
        if let Some(store) = super::own() {
            super::say(&store, &[]);
        }
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_songkeys_lihua_Buttons_deal(
        mut env: JNIEnv,
        _: JClass,
        app: JObject,
        id: JString,
        way: JString,
    ) {
        get_ready(&mut env, &app);
        let [id, way] = [id, way].map(|it| env.get_string(&it).map(String::from).unwrap_or_default());
        if let Ok(way) = way.parse() {
            super::deal(&id, way);
        }
    }

    /// Does once in this process, for what the engine asks of Android, what NSH does where it shows an app.
    fn get_ready(env: &mut JNIEnv, app: &JObject) {
        static READY: Once = Once::new();
        READY.call_once(|| set_up(env, app).expect("Java has room for two references"));
    }

    fn set_up(env: &mut JNIEnv, app: &JObject) -> Result<()> {
        let java = env.get_java_vm()?;
        let kept = env.new_global_ref(app)?;
        // SAFETY: both are what they are said to be, and nothing lets go of them while this process runs.
        unsafe {
            ndk_context::initialize_android_context(java.get_java_vm_pointer().cast(), kept.as_raw().cast());
        }
        mem::forget(kept);
        // SAFETY: it is the same thread's, for a crate that knows it by another version.
        let mut env = unsafe { jni_of_tls::EnvUnowned::from_raw(env.get_raw().cast()) };
        let _ = env
            .with_env(|env| {
                // SAFETY: Java keeps it for as long as `visit` runs.
                let app = unsafe { jni_of_tls::objects::JObject::from_raw(env, app.as_raw().cast()) };
                rustls_platform_verifier::android::init_with_env(env, app)
            })
            .into_outcome();
        Ok(())
    }
}
