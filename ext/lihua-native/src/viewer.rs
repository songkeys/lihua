//! A file, shown the way a phone does it: an iPhone reads PDFs, office files, pictures and films by itself and hands them
//! on from there, and Android leaves them to the app that the user has for them. A computer opens a file by its path.

pub use system::{keep, show};

/// Lets the user hand a file on, or keep it, as the phone does it everywhere.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub async fn share(path: String) -> Result<(), String> {
    use nsh_extra::share::{ShareRequest, show};
    show(ShareRequest::new().file(path)).await.map(drop).map_err(|error| error.message)
}

#[cfg(target_os = "ios")]
mod system {
    pub use super::share as keep;

    use std::cell::RefCell;

    use nsh_core::element::run_on_main_thread;
    use objc2::{
        AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, extern_class, msg_send, rc::Retained,
    };
    use objc2_foundation::{NSObject, NSString, NSURL};
    use objc2_ui_kit::{UIResponder, UIViewController};

    #[link(name = "QuickLook", kind = "framework")]
    unsafe extern "C" {}

    extern_class!(
        /// The crates know Quick Look only as it is on a Mac.
        #[unsafe(super(UIViewController, UIResponder, NSObject))]
        #[name = "QLPreviewController"]
        struct QuickLook;
    );

    define_class!(
        /// The one file that is shown.
        #[unsafe(super(NSObject))]
        #[ivars = Retained<NSURL>]
        struct Shown;

        impl Shown {
            #[unsafe(method(numberOfPreviewItemsInPreviewController:))]
            fn count(&self, _: &QuickLook) -> isize {
                1
            }

            #[unsafe(method_id(previewController:previewItemAtIndex:))]
            fn item(&self, _: &QuickLook, _: isize) -> Retained<NSURL> {
                self.ivars().clone()
            }
        }
    );

    thread_local! {
        /// Quick Look does not hold on to what tells it the file.
        static SHOWN: RefCell<Option<Retained<Shown>>> = const { RefCell::new(None) };
    }

    pub async fn show(path: String) -> Result<(), String> {
        let shown = run_on_main_thread(move || {
            let main = MainThreadMarker::new()?;
            let over = nsh_platform_ios::presenting_controller(main)?;
            let shown = Shown::alloc().set_ivars(NSURL::fileURLWithPath(&NSString::from_str(&path)));
            // SAFETY: each is a method of the class it is sent to, with what that takes.
            unsafe {
                let shown: Retained<Shown> = msg_send![super(shown), init];
                let look: Retained<QuickLook> = msg_send![QuickLook::alloc(main), init];
                let _: () = msg_send![&look, setDataSource: &*shown];
                over.presentViewController_animated_completion(&look, true, None);
                SHOWN.set(Some(shown));
            }
            Some(())
        });
        shown.await.ok().flatten().ok_or_else(|| "The file cannot be shown right now.".into())
    }
}

#[cfg(target_os = "android")]
mod system {
    use std::{path::Path, pin::Pin};

    use nsh::{
        activity::{self, ActivityError, ActivityResult, ContentUri, RESULT_OK},
        jni::{
            JNIEnv,
            errors::Result as Java,
            objects::{GlobalRef, JObject, JValue},
        },
    };
    use nsh_core::prelude::blocking;

    /// `Intent.FLAG_GRANT_READ_URI_PERMISSION`
    const MAY_READ: i32 = 1;

    /// Has another app do something with a file of ours, and waits until the user is back.
    async fn ask(
        path: &str,
        what: &str,
        says: impl FnOnce(&mut JNIEnv, &JObject, &ContentUri) -> Java<()>,
    ) -> Result<ActivityResult, ActivityError> {
        let started = nsh::with_env(|env| {
            let Ok(Some(file)) = activity::content_uri(env, Path::new(path)) else { return Ok(None) };
            let what = env.new_string(what)?;
            let intent = env.new_object("android/content/Intent", "(Ljava/lang/String;)V", &[JValue::Object(&what)])?;
            says(env, &intent, &file)?;
            // In a box, since its type names what it was started with, though it holds on to nothing of it.
            Ok(Some(Box::pin(activity::start_for_result(env, &intent)) as Pin<Box<dyn Future<Output = _> + Send>>))
        });
        match started {
            Ok(Some(started)) => started.await,
            _ => Err(ActivityError::Failed("That does not work with this file right now.".into())),
        }
    }

    pub async fn show(path: String) -> Result<(), String> {
        let shown = ask(&path, "android.intent.action.VIEW", |env, intent, file| {
            let kind = env.new_string(&file.mime)?;
            let to = "(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;";
            env.call_method(intent, "setDataAndType", to, &[JValue::Object(&file.uri), JValue::Object(&kind)])?;
            env.call_method(intent, "addFlags", "(I)Landroid/content/Intent;", &[JValue::Int(MAY_READ)])?;
            Ok(())
        });
        match shown.await {
            Err(ActivityError::NotFound) => Err("No app on this phone opens such a file.".into()),
            Err(error) => Err(error.to_string()),
            Ok(_) => Ok(()),
        }
    }

    /// Asks where a copy of a file is to lie, and puts it there.
    pub async fn keep(path: String) -> Result<(), String> {
        let place = ask(&path, "android.intent.action.CREATE_DOCUMENT", |env, intent, file| {
            let name = Path::new(&path).file_name().unwrap_or_default().to_string_lossy();
            let [kind, openable, title, name] =
                [&file.mime, "android.intent.category.OPENABLE", "android.intent.extra.TITLE", &name]
                    .map(|text| env.new_string(text));
            let (kind, openable, title, name) = (kind?, openable?, title?, name?);
            let one = "(Ljava/lang/String;)Landroid/content/Intent;";
            env.call_method(intent, "setType", one, &[JValue::Object(&kind)])?;
            env.call_method(intent, "addCategory", one, &[JValue::Object(&openable)])?;
            let two = "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;";
            env.call_method(intent, "putExtra", two, &[JValue::Object(&title), JValue::Object(&name)])?;
            Ok(())
        });
        let place = place.await.map_err(|error| error.to_string())?;
        // Whoever goes back has thought better of it.
        let Some(place) = place.data.filter(|_| place.code == RESULT_OK) else { return Ok(()) };
        let put = blocking(move || copy(&path, &place)).await.ok().flatten();
        put.ok_or_else(|| "The file could not be put there.".into())
    }

    /// Writes a file to the place that the user has picked in the system's own window.
    fn copy(from: &str, picked: &GlobalRef) -> Option<()> {
        lihua_core::android::ask(|env, app| {
            let place = env.call_method(picked, "getData", "()Landroid/net/Uri;", &[])?.l()?;
            let places = env.call_method(app, "getContentResolver", "()Landroid/content/ContentResolver;", &[])?.l()?;
            // Nothing is left of what was there before.
            let anew = env.new_string("wt")?;
            let open = "(Landroid/net/Uri;Ljava/lang/String;)Ljava/io/OutputStream;";
            let to = [JValue::Object(&place), JValue::Object(&anew)];
            let to = env.call_method(&places, "openOutputStream", open, &to)?.l()?;
            let from = env.new_string(from)?;
            let from = env.new_object("java/io/File", "(Ljava/lang/String;)V", &[JValue::Object(&from)])?;
            let from = env.call_method(&from, "toPath", "()Ljava/nio/file/Path;", &[])?.l()?;
            let all = "(Ljava/nio/file/Path;Ljava/io/OutputStream;)J";
            env.call_static_method("java/nio/file/Files", "copy", all, &[JValue::Object(&from), JValue::Object(&to)])?;
            env.call_method(&to, "close", "()V", &[])?;
            Ok(())
        })
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod system {
    pub async fn show(_: String) -> Result<(), String> {
        Err("A computer opens a file by its path.".into())
    }

    pub use show as keep;
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub use system::show as share;
