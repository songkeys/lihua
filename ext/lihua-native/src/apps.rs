//! The other apps on this computer, as far as Lihua has something to hand to them.

use serde::Serialize;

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
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use objc2::{AllocAnyThread, rc::autoreleasepool};
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSWorkspace};
    use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString, NSURL};

    pub fn opener(scheme: &str) -> Option<Option<String>> {
        autoreleasepool(|_| {
            let link = NSURL::URLWithString(&NSString::from_str(&format!("{scheme}://")))?;
            let app = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&link)?;
            Some(app.path().and_then(|path| icon(&path)))
        })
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
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::UI::Shell::{ASSOCF_IS_PROTOCOL, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW};

    pub fn opener(scheme: &str) -> Option<Option<String>> {
        let scheme: Vec<u16> = scheme.encode_utf16().chain([0]).collect();
        let mut length = 0;
        // SAFETY: the scheme ends with a zero. Without room for the answer it only says how long that is.
        let known = unsafe {
            let (how, what) = (ASSOCF_IS_PROTOCOL, ASSOCSTR_FRIENDLYAPPNAME);
            AssocQueryStringW(how, what, scheme.as_ptr(), null(), null_mut(), &mut length)
        };
        (known >= 0).then_some(None)
    }
}

/// A phone says it only of links that were named when the app was made.
#[cfg(any(target_os = "ios", target_os = "android"))]
mod system {
    pub fn opener(_: &str) -> Option<Option<String>> {
        None
    }
}

/// A desktop knows what opens what from lists: one of what the user has chosen, and one in every folder of apps.
#[cfg(target_os = "linux")]
mod system {
    use std::{
        env, fs,
        path::{Path, PathBuf},
    };

    pub fn opener(scheme: &str) -> Option<Option<String>> {
        let entry = format!("x-scheme-handler/{scheme}=");
        let names = |list: &PathBuf| {
            fs::read_to_string(list).is_ok_and(|list| list.lines().any(|line| line.starts_with(&entry)))
        };
        lists().iter().any(names).then_some(None)
    }

    fn lists() -> Vec<PathBuf> {
        let home = env::var_os("HOME").unwrap_or_default();
        let own = |name, usual| env::var_os(name).map_or_else(|| Path::new(&home).join(usual), PathBuf::from);
        let shared = env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let folders = [own("XDG_DATA_HOME", ".local/share")].into_iter().chain(env::split_paths(&shared));
        let mut lists: Vec<_> = folders.map(|folder| folder.join("applications/mimeinfo.cache")).collect();
        lists.push(own("XDG_CONFIG_HOME", ".config").join("mimeapps.list"));
        lists
    }
}
