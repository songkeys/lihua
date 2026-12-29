//! The `lihua` command that comes with the app, and what makes assistants on
//! this computer find it.

use std::{env, io, path::PathBuf, process};

use serde_json::{Value, json};

/// Where the command is in the app. One run from its source has none.
fn carried() -> Option<PathBuf> {
    let app = env::current_exe().ok()?;
    let assets = if cfg!(target_os = "macos") { "../Resources/nsh/assets" } else { "nsh/assets" };
    let command = app.parent()?.join(assets).join("bin").join(format!("lihua{}", env::consts::EXE_SUFFIX));
    // With the slashes of the system, and without the extra letters that `canonicalize` puts in front on Windows.
    if cfg!(windows) {
        std::path::absolute(command).ok().filter(|it| it.is_file())
    } else {
        command.canonicalize().ok()
    }
}

/// Where the command is once it is installed, whether it is, and where the app
/// has it. `None` when the app has none.
pub fn place() -> Option<Value> {
    let carried = carried()?;
    let (path, installed) = shells::find(&carried)?;
    Some(json!({ "installed": installed, "path": path, "carried": carried }))
}

/// Makes shells find the command, and has it write down for the assistants how
/// it is used.
pub fn install() -> io::Result<()> {
    let command = carried().ok_or(io::ErrorKind::NotFound)?;
    shells::show(&command)?;
    let told = process::Command::new(command).args(["skill", "install"]).output()?;
    if told.status.success() { Ok(()) } else { Err(io::Error::other(String::from_utf8_lossy(&told.stderr).trim())) }
}

/// A link to the command, in a folder where shells look.
#[cfg(unix)]
mod shells {
    use std::{
        env, fs, io,
        os::unix::fs::symlink,
        path::{Path, PathBuf},
    };

    fn link() -> Option<PathBuf> {
        Some(PathBuf::from(env::var_os("HOME")?).join(".local/bin/lihua"))
    }

    pub fn find(command: &Path) -> Option<(PathBuf, bool)> {
        let link = link()?;
        let there = link.canonicalize().is_ok_and(|there| there == command);
        Some((link, there))
    }

    /// Makes the link, in place of one that led somewhere else.
    pub fn show(command: &Path) -> io::Result<()> {
        let link = link().ok_or(io::ErrorKind::NotFound)?;
        if let Some(folder) = link.parent() {
            fs::create_dir_all(folder)?;
        }
        if link.is_symlink() {
            fs::remove_file(&link)?;
        }
        symlink(command, link)
    }
}

/// The folder of the command, on the user's path. Windows keeps links for
/// administrators.
#[cfg(windows)]
mod shells {
    use std::{
        io,
        path::{Path, PathBuf},
        ptr::null_mut,
    };

    use windows_registry::{CURRENT_USER, Key};
    use windows_sys::{
        Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE},
        w,
    };

    /// The user's own path, which may not be there.
    fn path(environment: &Key) -> io::Result<String> {
        match environment.get_string("Path").map_err(io::Error::from) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            path => path,
        }
    }

    fn folder(command: &Path) -> Option<&str> {
        command.parent()?.to_str()
    }

    fn leads_to(path: &str, folder: &str) -> bool {
        path.split(';').any(|one| one.trim_end_matches('\\').eq_ignore_ascii_case(folder))
    }

    pub fn find(command: &Path) -> Option<(PathBuf, bool)> {
        let path = CURRENT_USER.open("Environment").map_err(io::Error::from).and_then(|it| path(&it));
        let there = path.is_ok_and(|path| folder(command).is_some_and(|folder| leads_to(&path, folder)));
        Some((command.to_owned(), there))
    }

    pub fn show(command: &Path) -> io::Result<()> {
        let environment = CURRENT_USER.create("Environment")?;
        let (path, folder) = (path(&environment)?, folder(command).ok_or(io::ErrorKind::InvalidFilename)?);
        if leads_to(&path, folder) {
            return Ok(());
        }
        let all: Vec<_> = path.split(';').filter(|one| !one.is_empty()).chain([folder]).collect();
        environment.set_expand_string("Path", all.join(";"))?;
        // What is opened from now on knows it.
        // SAFETY: the text is static, and nobody writes to the answer that is not asked for.
        unsafe {
            let what = w!("Environment") as isize;
            SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, what, SMTO_ABORTIFHUNG, 1000, null_mut());
        }
        Ok(())
    }
}
