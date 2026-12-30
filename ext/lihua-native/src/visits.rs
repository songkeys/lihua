//! Has a phone look for new mail while Lihua is not open. The phone says when: an iPhone goes by when and how often one
//! uses an app, and Android does it once in a quarter of an hour at most. So it may be a while before one hears of a
//! letter. What the user has put off until some time does not wait for that.

use std::{sync::mpsc, time::Duration};

use lihua_core::{
    Event, Store,
    store::{self, Whose},
};
use lihua_sync::Machine;

use crate::notices;
#[cfg(target_os = "ios")]
pub use system::expect;

/// iOS gives half a minute.
const LIMIT: Duration = Duration::from_secs(25);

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
fn own() -> Option<Store> {
    let Ok(Some((Whose::Own, dir))) = store::find() else { return None };
    Store::open(dir).ok()
}

/// Looks for new mail once, and tells of it.
fn visit() {
    let Some(store) = own() else { return };
    let (tell, told) = mpsc::channel();
    let visited = lihua_sync::visit(store.dir(), &Machine::Own, LIMIT, move |event| _ = tell.send(event));
    // As long as Lihua is open it says everything itself.
    if !matches!(visited, Ok(false)) {
        // The next visit goes on where this one had to stop. If something is wrong, Lihua says so once it is open.
        say(&store, &told.try_iter().collect::<Vec<_>>());
    }
}

/// Says what has happened and what has come due, and plans the rest.
fn say(store: &Store, events: &[Event]) {
    let _ = notices::tell(store, events).and_then(|()| notices::plan(store));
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

    /// Says what iOS is to call. To be called once, before the app runs.
    pub fn expect() {
        let visit = RcBlock::new(|task: NonNull<BGTask>| {
            plan(true);
            super::visit();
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

/// `android/Visits.java` and `android/Reminders.java` are what Android calls.
#[cfg(target_os = "android")]
mod system {
    use std::{mem, sync::Once};

    use nsh::jni::{
        JNIEnv,
        errors::Result,
        objects::{JClass, JObject, JValue},
    };

    use crate::java;

    pub fn plan(wanted: bool) {
        java::ask("Visits", |env, class, app| {
            let given = [JValue::Object(app), JValue::Bool(wanted.into())];
            env.call_static_method(class, "plan", "(Landroid/content/Context;Z)V", &given)?.v()
        });
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_songkeys_lihua_Visits_visit(mut env: JNIEnv, _: JClass, app: JObject) {
        get_ready(&mut env, &app);
        super::visit();
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_songkeys_lihua_Reminders_remind(mut env: JNIEnv, _: JClass, app: JObject) {
        get_ready(&mut env, &app);
        if let Some(store) = super::own() {
            super::say(&store, &[]);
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
