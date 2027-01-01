//! A page on paper, or as a PDF: every system makes either from where it asks how something is to be printed. On a Mac, an
//! iPhone and Android the page is loaded into a web view that nobody sees, and the system prints what that holds. Windows
//! and Linux only print one that lies in a window of the app (`components/Printer.tsx`).

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
pub use system::print;

#[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "android")))]
pub async fn print(_: String, _: String, _: Vec<f64>) -> Result<(), String> {
    Err("Only a page in a window can be printed here.".into())
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod system {
    use std::cell::Cell;
    #[cfg(target_os = "macos")]
    use std::ffi::c_void;

    use nsh_core::element::run_on_main_thread;
    use objc2::{
        DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send,
        rc::Retained,
        runtime::{AnyClass, AnyObject},
        sel,
    };
    #[cfg(target_os = "macos")]
    use objc2_app_kit::{
        NSApplication, NSPrintInfo, NSPrintOperation, NSPrintPanelOptions, NSView as View, NSWindow as Window,
    };
    #[cfg(target_os = "macos")]
    use objc2_foundation::NSCopying;
    use objc2_foundation::{NSBundle, NSObject, NSPoint, NSRect, NSSize, NSString, NSURL, ns_string};
    #[cfg(target_os = "ios")]
    use objc2_ui_kit::{
        UIDevice, UIEdgeInsets, UIPrintInfo, UIPrintInteractionController, UIUserInterfaceIdiom, UIView as View,
        UIViewController as Window,
    };
    use tokio::sync::oneshot;

    /// What stays white at the edges of the paper, in points.
    const MARGIN: f64 = 42.0;

    struct Page {
        view: Retained<View>,
        title: Retained<NSString>,
        /// What the system asks over.
        over: Retained<Window>,
        /// Beside what an iPad does, in there.
        #[cfg(target_os = "ios")]
        place: NSRect,
        /// Whoever waits for the system to ask.
        waits: Cell<Option<oneshot::Sender<()>>>,
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[ivars = Page]
        struct Job;

        impl Job {
            #[unsafe(method(webView:didFinishNavigation:))]
            fn loaded(&self, _: &View, _: Option<&AnyObject>) {
                self.ask();
            }

            /// Pictures that are slow to come from somewhere are not waited for.
            #[unsafe(method(late))]
            fn late(&self) {
                self.ask();
            }

            /// Lets go of the job that it was given.
            #[cfg(target_os = "macos")]
            #[unsafe(method(printOperationDidRun:success:contextInfo:))]
            fn done(&self, _: &NSPrintOperation, _: bool, job: *mut c_void) {
                // SAFETY: it is what `ask` made into one, and nobody else takes it back.
                drop(unsafe { Retained::from_raw(job.cast::<Job>()) });
            }
        }
    );

    impl Job {
        /// Has the system ask the user, once.
        fn ask(&self) {
            let Some(waits) = self.ivars().waits.take() else { return };
            self.run();
            let _ = waits.send(());
        }

        #[cfg(target_os = "macos")]
        fn run(&self) {
            let Page { view, title, over, .. } = self.ivars();
            // The paper is the one that the user last had.
            let info = NSPrintInfo::sharedPrintInfo().copy();
            info.setTopMargin(MARGIN);
            info.setBottomMargin(MARGIN);
            info.setLeftMargin(MARGIN);
            info.setRightMargin(MARGIN);
            // SAFETY: it is a method of the view, with what that takes.
            let operation: Retained<NSPrintOperation> = unsafe { msg_send![view, printOperationWithPrintInfo: &*info] };
            // All pages are empty without this.
            if let Some(pages) = operation.view() {
                pages.setFrame(view.bounds());
            }
            operation.setJobTitle(Some(title));
            let panel = operation.printPanel();
            let more = NSPrintPanelOptions::ShowsPaperSize
                | NSPrintPanelOptions::ShowsOrientation
                | NSPrintPanelOptions::ShowsScaling;
            panel.setOptions(panel.options() | more);
            let job = Retained::into_raw(self.retain());
            // SAFETY: the method has this form. The operation does not hold on to who hears of its end, so it takes the
            // job along.
            unsafe {
                operation.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
                    over,
                    Some(self),
                    Some(sel!(printOperationDidRun:success:contextInfo:)),
                    job.cast(),
                );
            }
        }

        #[cfg(target_os = "ios")]
        fn run(&self) {
            let Page { view, title, over, place, .. } = self.ivars();
            let main = self.mtm();
            let info = UIPrintInfo::printInfo(main);
            info.setJobName(title);
            let pages = view.viewPrintFormatter();
            pages.setPerPageContentInsets(UIEdgeInsets { top: MARGIN, left: MARGIN, bottom: MARGIN, right: MARGIN });
            let printer = UIPrintInteractionController::sharedPrintController(main);
            printer.setPrintInfo(Some(&info));
            printer.setPrintFormatter(Some(&pages));
            // It holds on to the job for as long as it prints.
            let job = self.retain();
            let done = block2::RcBlock::new(move |_, _, _| {
                let _ = &job;
            });
            let done = block2::RcBlock::as_ptr(&done);
            // SAFETY: the block takes what it is called with, and is copied.
            unsafe {
                if UIDevice::currentDevice(main).userInterfaceIdiom() == UIUserInterfaceIdiom::Pad
                    && let Some(over) = over.view()
                {
                    printer.presentFromRect_inView_animated_completionHandler(*place, &over, true, done);
                } else {
                    printer.presentAnimated_completionHandler(true, done);
                }
            }
        }
    }

    /// A web view for one page, which runs no scripts of it. What belongs to it is loaded once somebody wants one.
    fn web_view(_: MainThreadMarker) -> Option<Retained<View>> {
        let framework = NSBundle::bundleWithPath(ns_string!("/System/Library/Frameworks/WebKit.framework"))?;
        // About as wide as the paper.
        let frame = NSRect::new(NSPoint::ZERO, NSSize::new(595.0, 842.0));
        // SAFETY: it is the system's own, and each is a method of the class it is sent to, with what that takes.
        unsafe {
            framework.load();
            let settings: Retained<AnyObject> = msg_send![AnyClass::get(c"WKWebViewConfiguration")?, new];
            let nothing: Retained<AnyObject> = msg_send![AnyClass::get(c"WKWebsiteDataStore")?, nonPersistentDataStore];
            let _: () = msg_send![&settings, setWebsiteDataStore: &*nothing];
            let pages: Retained<AnyObject> = msg_send![&settings, defaultWebpagePreferences];
            let _: () = msg_send![&pages, setAllowsContentJavaScript: false];
            let view: objc2::rc::Allocated<View> = msg_send![AnyClass::get(c"WKWebView")?, alloc];
            Some(msg_send![view, initWithFrame: frame, configuration: &*settings])
        }
    }

    /// Returns once the system asks.
    pub async fn print(
        page: String,
        title: String,
        #[cfg_attr(target_os = "macos", expect(unused))] place: Vec<f64>,
    ) -> Result<(), String> {
        let (waits, asks) = oneshot::channel();
        let begun = run_on_main_thread(move || {
            let main = MainThreadMarker::new()?;
            #[cfg(target_os = "macos")]
            let over = NSApplication::sharedApplication(main).mainWindow()?;
            // It asks already.
            #[cfg(target_os = "macos")]
            if over.attachedSheet().is_some() {
                return Some(());
            }
            #[cfg(target_os = "ios")]
            let over = nsh_platform_ios::presenting_controller(main)?;
            let view = web_view(main)?;
            let title = NSString::from_str(&title);
            let job = Page {
                view: view.clone(),
                title,
                over,
                #[cfg(target_os = "ios")]
                place: match place[..] {
                    [x, y, width, height] => NSRect::new(NSPoint::new(x, y), NSSize::new(width, height)),
                    _ => NSRect::ZERO,
                },
                waits: Cell::new(Some(waits)),
            };
            // SAFETY: each is a method of the class it is sent to, with what that takes.
            unsafe {
                let job: Retained<Job> = msg_send![super(Job::alloc(main).set_ivars(job)), init];
                let _: () = msg_send![&view, setNavigationDelegate: &*job];
                let page = NSString::from_str(&page);
                let _: Option<Retained<AnyObject>> = msg_send![&view, loadHTMLString: &*page, baseURL: None::<&NSURL>];
                // This holds on to the job, which nobody else does until the system has asked.
                let _: () =
                    msg_send![&job, performSelector: sel!(late), withObject: None::<&AnyObject>, afterDelay: 10.0f64];
            }
            Some(())
        });
        begun.await.ok().flatten().ok_or("It cannot be printed right now.")?;
        let _ = asks.await;
        Ok(())
    }
}

#[cfg(target_os = "android")]
mod system {
    use nsh::{
        jni::objects::{JClass, JValue},
        presenting_activity, with_env,
    };
    use nsh_core::element::run_on_main_thread;

    pub async fn print(page: String, title: String, _: Vec<f64>) -> Result<(), String> {
        let begun = run_on_main_thread(move || {
            with_env(|env| {
                let Some(activity) = presenting_activity(env)? else { return Ok(false) };
                let classes = env.call_method(&activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?.l()?;
                let name = env.new_string("io.github.songkeys.lihua.Printer")?;
                let find = "(Ljava/lang/String;)Ljava/lang/Class;";
                let class: JClass = env.call_method(&classes, "loadClass", find, &[JValue::Object(&name)])?.l()?.into();
                let (page, title) = (env.new_string(page)?, env.new_string(title)?);
                let takes = "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;)V";
                let with = [JValue::Object(&activity), JValue::Object(&page), JValue::Object(&title)];
                env.call_static_method(&class, "print", takes, &with)?;
                Ok(true)
            })
        });
        match begun.await {
            Ok(Ok(true)) => Ok(()),
            _ => Err("It cannot be printed right now.".into()),
        }
    }
}
