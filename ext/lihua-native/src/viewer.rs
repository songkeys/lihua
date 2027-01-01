//! A file, shown without an app for it. An iPhone reads PDFs, office files, pictures and films by itself and hands them on
//! from there, and a Mac has a panel for them that goes from one to the next. Android leaves them to the app that the user
//! has for them. Any computer opens a file by its path.

#[cfg(any(target_os = "ios", target_os = "android"))]
pub use system::show;
#[cfg(target_os = "android")]
pub use system::{keep, keep_all};
#[cfg(target_os = "macos")]
pub use system::{look, look_on};

#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub async fn show(_: String) -> Result<(), String> {
    Err("A computer opens a file by its path.".into())
}

#[cfg(not(target_os = "macos"))]
pub async fn look(_: Vec<String>, _: u32, _: String, _: Vec<f64>) -> Result<Option<u32>, String> {
    Err("Only a Mac has a panel for this.".into())
}

#[cfg(not(target_os = "macos"))]
pub async fn look_on(_: u32, _: Option<String>) -> Result<Option<u32>, String> {
    Ok(None)
}

/// An iPhone asks for the place in the same sheet that hands a file on, and a computer in its window for saving.
#[cfg(not(target_os = "android"))]
pub async fn keep(_: String) -> Result<(), String> {
    Err("Only Android has a window for this alone.".into())
}

/// Elsewhere the user chooses a folder for them, or hands them on all at once.
#[cfg(not(target_os = "android"))]
pub async fn keep_all(_: Vec<String>) -> Result<(), String> {
    Err("Only Android has a place for this.".into())
}

#[cfg(target_os = "ios")]
mod system {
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
    use std::path::Path;

    use nsh::{
        activity::{self, ActivityError, ActivityResult, ContentUri, RESULT_OK},
        jni::{
            JNIEnv,
            errors::Result as Java,
            objects::{GlobalRef, JObject, JValue},
        },
    };
    use nsh_core::prelude::blocking;

    use crate::java;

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
            Ok(Some(activity::start_for_result(env, &intent)))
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

    /// Puts copies of files among the user's downloads. To pick a folder for them, Android offers any other but that one.
    pub async fn keep_all(paths: Vec<String>) -> Result<(), String> {
        let put = blocking(move || {
            java::ask("Downloads", |env, class, app| {
                let all = env.new_object_array(paths.len() as i32, "java/lang/String", JObject::null())?;
                for (at, path) in (0..).zip(&paths) {
                    let path = env.new_string(path)?;
                    env.set_object_array_element(&all, at, path)?;
                }
                let with = [JValue::Object(app), JValue::Object(&all)];
                env.call_static_method(class, "add", "(Landroid/content/Context;[Ljava/lang/String;)V", &with)?;
                Ok(())
            })
        });
        put.await.ok().flatten().ok_or_else(|| "The files could not be put among the downloads.".into())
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

#[cfg(target_os = "macos")]
mod system {
    use std::{
        cell::RefCell,
        ptr,
        sync::{Mutex, OnceLock},
    };

    use nsh_core::element::run_on_main_thread;
    use objc2::{
        AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
        runtime::AnyClass,
    };
    use objc2_app_kit::{NSApplication, NSPanel, NSResponder};
    use objc2_foundation::{NSBundle, NSObject, NSPoint, NSRect, NSSize, NSString, NSURL, ns_string};
    use tokio::sync::oneshot;

    /// Whoever waits to hear which file the panel goes to that is not here yet, or that it was closed.
    static WAITS: Mutex<Option<oneshot::Sender<Option<u32>>>> = Mutex::new(None);

    fn want(next: Option<u32>) {
        if let Some(waits) = WAITS.lock().unwrap().take() {
            let _ = waits.send(next);
        }
    }

    struct File {
        at: u32,
        name: String,
        path: OnceLock<String>,
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[ivars = File]
        struct Item;

        impl Item {
            /// Without one the panel says that it is still coming. It asks for those next to the one on show as well.
            #[unsafe(method_id(previewItemURL))]
            fn url(&self) -> Option<Retained<NSURL>> {
                let File { at, path, .. } = self.ivars();
                if path.get().is_none() && MainThreadMarker::new().and_then(shown) == Some(*at) {
                    want(Some(*at));
                }
                path.get().map(|path| NSURL::fileURLWithPath(&NSString::from_str(path)))
            }

            #[unsafe(method_id(previewItemTitle))]
            fn title(&self) -> Retained<NSString> {
                NSString::from_str(&self.ivars().name)
            }
        }
    );

    #[derive(Default)]
    struct Files {
        items: Vec<Retained<Item>>,
        /// Which of them it begins with, and where that lies on the screen.
        first: usize,
        place: NSRect,
    }

    define_class!(
        /// Has the files for the panel, which looks behind the window that has the keys for somebody who does.
        #[unsafe(super(NSResponder, NSObject))]
        #[thread_kind = MainThreadOnly]
        #[ivars = RefCell<Files>]
        struct Shelf;

        impl Shelf {
            #[unsafe(method(acceptsPreviewPanelControl:))]
            fn accepts(&self, _: &NSPanel) -> bool {
                true
            }

            #[unsafe(method(beginPreviewPanelControl:))]
            fn begin(&self, panel: &NSPanel) {
                // SAFETY: the panel takes any object for these, and does not hold on to it.
                unsafe {
                    let _: () = msg_send![panel, setDataSource: self];
                    let _: () = msg_send![panel, setDelegate: self];
                }
            }

            #[unsafe(method(endPreviewPanelControl:))]
            fn end(&self, panel: &NSPanel) {
                // SAFETY: as above.
                unsafe {
                    let _: () = msg_send![panel, setDataSource: None::<&Shelf>];
                    let _: () = msg_send![panel, setDelegate: None::<&Shelf>];
                }
                want(None);
            }

            #[unsafe(method(numberOfPreviewItemsInPreviewPanel:))]
            fn count(&self, _: &NSPanel) -> isize {
                self.ivars().borrow().items.len() as isize
            }

            #[unsafe(method_id(previewPanel:previewItemAtIndex:))]
            fn item(&self, _: &NSPanel, at: isize) -> Option<Retained<Item>> {
                self.ivars().borrow().items.get(at as usize).cloned()
            }

            /// It grows from there as it opens and goes back as it closes, and fades with any other.
            #[unsafe(method(previewPanel:sourceFrameOnScreenForPreviewItem:))]
            fn place(&self, _: &NSPanel, item: &Item) -> NSRect {
                let Files { first, place, .. } = *self.ivars().borrow();
                if item.ivars().at as usize == first { place } else { NSRect::ZERO }
            }
        }
    );

    thread_local! {
        static SHELF: RefCell<Option<Retained<Shelf>>> = const { RefCell::new(None) };
    }

    /// The panel that all of the app shares. It is loaded once somebody wants it.
    fn panel() -> Option<Retained<NSPanel>> {
        let framework = NSBundle::bundleWithPath(ns_string!("/System/Library/Frameworks/QuickLookUI.framework"))?;
        // SAFETY: it is the system's own, and what it is asked for is a panel.
        unsafe {
            framework.load();
            msg_send![AnyClass::get(c"QLPreviewPanel")?, sharedPreviewPanel]
        }
    }

    /// Which file the panel is at.
    fn shown(_: MainThreadMarker) -> Option<u32> {
        // SAFETY: it is a method of the panel, and takes nothing.
        let at: isize = unsafe { msg_send![&panel()?, currentPreviewItemIndex] };
        at.try_into().ok()
    }

    /// Has the panel show the first of these files, which is here already, and go on to the others. If it is open, this
    /// closes it. The place is where that file lies in the window.
    pub async fn look(names: Vec<String>, first: u32, path: String, place: Vec<f64>) -> Result<Option<u32>, String> {
        waiting(move |main| {
            let panel = panel()?;
            if panel.isVisible() {
                panel.orderOut(None);
                return None;
            }
            let app = NSApplication::sharedApplication(main);
            let window = app.keyWindow().or_else(|| app.mainWindow())?;
            let item = |(at, name)| {
                let file = File { at: at as u32, name, path: OnceLock::new() };
                // SAFETY: it is only made as any object is.
                unsafe { msg_send![super(Item::alloc().set_ivars(file)), init] }
            };
            let items: Vec<Retained<Item>> = names.into_iter().enumerate().map(item).collect();
            let first = first as usize;
            let _ = items.get(first)?.ivars().path.set(path);
            let place = match place[..] {
                [x, y, width, height] => {
                    let there = NSRect::new(NSPoint::new(x, y), NSSize::new(width, height));
                    window.contentView().map(|view| window.convertRectToScreen(view.convertRect_toView(there, None)))
                }
                _ => None,
            };
            let files = Files { items, first, place: place.unwrap_or(NSRect::ZERO) };
            SHELF.with_borrow_mut(|shelf| {
                let shelf = shelf.get_or_insert_with(|| {
                    // SAFETY: as above.
                    unsafe { msg_send![super(Shelf::alloc(main).set_ivars(RefCell::default())), init] }
                });
                shelf.ivars().replace(files);
                // SAFETY: neither is held on to, and the shelf stays as long as the app.
                unsafe {
                    let behind = window.nextResponder();
                    if behind.as_deref().is_none_or(|behind| !ptr::eq(behind, &***shelf)) {
                        shelf.setNextResponder(behind.as_deref());
                        window.setNextResponder(Some(shelf));
                    }
                }
            });
            panel.makeKeyAndOrderFront(None);
            // SAFETY: both are methods of the panel, with what they take.
            unsafe {
                let _: () = msg_send![&panel, reloadData];
                let _: () = msg_send![&panel, setCurrentPreviewItemIndex: first as isize];
            }
            Some(())
        })
        .await
    }

    /// Has it show the one that it waits for. If that could not be had, the panel closes: the window says why.
    pub async fn look_on(at: u32, path: Option<String>) -> Result<Option<u32>, String> {
        waiting(move |main| {
            let (panel, now) = (panel()?, shown(main)?);
            let items = SHELF.with_borrow(|shelf| Some(shelf.as_ref()?.ivars().borrow().items.clone()))?;
            if let Some(path) = path {
                let _ = items.get(at as usize)?.ivars().path.set(path);
            }
            let is_here = items.get(now as usize)?.ivars().path.get().is_some();
            match (now == at, is_here) {
                // SAFETY: as above.
                (true, true) => unsafe { msg_send![&panel, refreshCurrentPreviewItem] },
                (true, false) => panel.orderOut(None),
                (false, true) => {}
                (false, false) => want(Some(now)),
            }
            panel.isVisible().then_some(())
        })
        .await
    }

    /// Does something with the panel, and waits for what it wants after that. If there is nothing done, that is nothing.
    async fn waiting(
        work: impl FnOnce(MainThreadMarker) -> Option<()> + Send + 'static,
    ) -> Result<Option<u32>, String> {
        let done = run_on_main_thread(move || {
            let (waits, next) = oneshot::channel();
            *WAITS.lock().unwrap() = Some(waits);
            work(MainThreadMarker::new()?).map(|()| next)
        });
        match done.await.map_err(|error| error.to_string())? {
            Some(next) => Ok(next.await.ok().flatten()),
            None => Ok(None),
        }
    }
}
