//! The other apps on this computer, as far as Lihua has something to hand to them, or they to Lihua.

use serde::Serialize;

pub use system::{become_mail_app, is_mail_app};

/// The app that opens links of a kind.
#[derive(Serialize)]
pub struct Opener {
    scheme: String,
    /// What it looks like, as a small PNG in base 64. Only a Mac tells.
    icon: Option<String>,
}

/// Who opens links with these schemes, for those that anybody does.
pub fn openers(schemes: Vec<String>) -> Vec<Opener> {
    let opener = |scheme: String| system::opener(&scheme).map(|icon| Opener { scheme, icon });
    schemes.into_iter().filter_map(opener).collect()
}

#[cfg(target_os = "macos")]
mod system {
    use std::cell::Cell;

    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use block2::RcBlock;
    use objc2::{
        AllocAnyThread,
        rc::{Retained, autoreleasepool},
    };
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSWorkspace};
    use objc2_foundation::{NSBundle, NSDictionary, NSError, NSPoint, NSRect, NSSize, NSString, NSURL, ns_string};
    use tokio::sync::oneshot;

    fn app_for(link: &str) -> Option<Retained<NSURL>> {
        let link = NSURL::URLWithString(&NSString::from_str(link))?;
        NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&link)
    }

    pub fn opener(scheme: &str) -> Option<Option<String>> {
        autoreleasepool(|_| {
            let app = app_for(&format!("{scheme}://"))?;
            Some(app.path().and_then(|path| icon(&path)))
        })
    }

    /// Whether links to mail addresses lead to Lihua.
    pub fn is_mail_app() -> bool {
        autoreleasepool(|_| {
            let app = app_for("mailto:").and_then(|app| NSBundle::bundleWithURL(&app));
            app.is_some_and(|app| app.bundleIdentifier() == NSBundle::mainBundle().bundleIdentifier())
        })
    }

    /// Has them lead here. The Mac may ask the user first, and is waited for until they have answered.
    pub async fn become_mail_app() -> Result<(), String> {
        let (answer, answered) = oneshot::channel();
        let answer = Cell::new(Some(answer));
        autoreleasepool(|_| {
            // Were they to say no, the Mac would call it an error.
            let then = RcBlock::new(move |_: *mut NSError| drop(answer.take()));
            NSWorkspace::sharedWorkspace().setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(
                &NSBundle::mainBundle().bundleURL(),
                ns_string!("mailto"),
                Some(&then),
            );
        });
        let _: Result<(), _> = answered.await;
        Ok(())
    }

    /// Sharp where a point is two pixels wide, at the size of the other icons.
    fn icon(app: &NSString) -> Option<String> {
        let image = NSWorkspace::sharedWorkspace().iconForFile(app);
        let mut size = NSRect::new(NSPoint::ZERO, NSSize::new(32.0, 32.0));
        // SAFETY: the size outlives the call, and neither it nor the one after gets anything that has to be of a kind.
        let png = unsafe {
            let image = image.CGImageForProposedRect_context_hints(&mut size, None, None)?;
            NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &image)
                .representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())?
        };
        Some(STANDARD.encode(png.to_vec()))
    }
}

#[cfg(windows)]
mod system {
    use std::{
        env, fs,
        ptr::{null, null_mut},
    };

    use windows_sys::Win32::UI::{
        Shell::{
            ASSOCF_IS_PROTOCOL, ASSOCSTR, ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW,
            ShellExecuteW,
        },
        WindowsAndMessaging::SW_SHOWNORMAL,
    };

    /// Something about the app that opens links with a scheme.
    fn ask(scheme: &str, what: ASSOCSTR) -> Option<String> {
        let scheme: Vec<u16> = scheme.encode_utf16().chain([0]).collect();
        // SAFETY: the scheme ends with a zero, and there is room for as much as `length` says.
        let ask = |answer: *mut u16, length: &mut u32| unsafe {
            AssocQueryStringW(ASSOCF_IS_PROTOCOL, what, scheme.as_ptr(), null(), answer, length) >= 0
        };
        // Without room for the answer it only says how long that is, with the zero at its end.
        let mut length = 0;
        let known = ask(null_mut(), &mut length);
        let mut answer = vec![0; length as usize];
        (known && ask(answer.as_mut_ptr(), &mut length))
            .then(|| String::from_utf16_lossy(&answer).trim_end_matches('\0').to_owned())
    }

    pub fn opener(scheme: &str) -> Option<Option<String>> {
        ask(scheme, ASSOCSTR_FRIENDLYAPPNAME).map(|_| None)
    }

    /// Whether links to mail addresses lead to Lihua.
    pub fn is_mail_app() -> bool {
        let there = ask("mailto", ASSOCSTR_EXECUTABLE).and_then(|path| fs::canonicalize(path).ok());
        there.is_some() && there == env::current_exe().and_then(fs::canonicalize).ok()
    }

    /// Shows where they choose that. Windows lets no app do it for them.
    pub async fn become_mail_app() -> Result<(), String> {
        // Before Windows 11 it does not take the name, and shows the settings for all apps.
        let page = "ms-settings:defaultapps?registeredAppUser=io.github.songkeys.lihua\0";
        let page: Vec<u16> = page.encode_utf16().collect();
        // SAFETY: the page ends with a zero, and the rest is not given.
        let shown = unsafe { ShellExecuteW(null_mut(), null(), page.as_ptr(), null(), null(), SW_SHOWNORMAL) };
        if shown as usize > 32 { Ok(()) } else { Err("The settings of Windows could not be opened.".into()) }
    }
}

/// A phone says it only of links that were named when the app was made.
#[cfg(any(target_os = "ios", target_os = "android"))]
mod system {
    pub fn opener(_: &str) -> Option<Option<String>> {
        None
    }

    pub fn is_mail_app() -> bool {
        false
    }

    pub async fn become_mail_app() -> Result<(), String> {
        Err("A phone does not let an app ask for that.".into())
    }
}

#[cfg(target_os = "linux")]
mod system {
    use gio::{AppInfo, prelude::AppInfoExt};

    const MAIL: &str = "x-scheme-handler/mailto";

    pub fn opener(scheme: &str) -> Option<Option<String>> {
        AppInfo::default_for_uri_scheme(scheme).map(|_| None)
    }

    fn is_lihua(app: &AppInfo) -> bool {
        app.id().is_some_and(|id| id == "io.github.songkeys.lihua.desktop")
    }

    /// Whether links to mail addresses lead to Lihua.
    pub fn is_mail_app() -> bool {
        AppInfo::default_for_type(MAIL, false).is_some_and(|app| is_lihua(&app))
    }

    /// Has them lead here.
    pub async fn become_mail_app() -> Result<(), String> {
        let lihua = AppInfo::all_for_type(MAIL).into_iter().find(is_lihua);
        let lihua = lihua.ok_or("This desktop does not know of Lihua yet. Install it first.")?;
        lihua.set_as_default_for_type(MAIL).map_err(|error| error.to_string())
    }
}
