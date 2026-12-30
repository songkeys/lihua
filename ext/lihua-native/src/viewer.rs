//! A file, shown the way an iPhone does it: that reads PDFs, office files, pictures and films by itself, and hands them
//! on from there. A computer opens a file by its path.

pub use system::{share, show};

#[cfg(target_os = "ios")]
mod system {
    use std::cell::RefCell;

    use nsh_core::element::run_on_main_thread;
    use nsh_extra::share::{self, ShareRequest};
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

    /// Lets the user hand a file on, or keep it, as the phone does it everywhere.
    pub async fn share(path: String) -> Result<(), String> {
        share::show(ShareRequest::new().file(path)).await.map(drop).map_err(|error| error.message)
    }
}

#[cfg(not(target_os = "ios"))]
mod system {
    pub async fn show(_: String) -> Result<(), String> {
        Err("A computer opens a file by its path.".into())
    }

    pub use show as share;
}
