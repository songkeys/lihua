//! The `lihua` command that comes with the app, and the link by which a shell
//! finds it.

#[cfg(unix)]
use std::os::unix::fs::symlink;
#[cfg(windows)]
use std::os::windows::fs::symlink_file as symlink;
use std::{env, fs, io, path::PathBuf};

/// Where the command is in the app. One run from its source has none.
fn carried() -> Option<PathBuf> {
    let app = env::current_exe().ok()?;
    let assets = if cfg!(target_os = "macos") { "../Resources/nsh/assets" } else { "nsh/assets" };
    app.parent()?.join(assets).join("bin/lihua").canonicalize().ok()
}

fn link() -> Option<PathBuf> {
    Some(PathBuf::from(env::var_os("HOME")?).join(".local/bin/lihua"))
}

/// Whether the link is there, or `None` when the app has no command to link to.
pub fn installed() -> Option<bool> {
    let command = carried()?;
    Some(link().and_then(|link| link.canonicalize().ok()) == Some(command))
}

/// Makes the link, in place of one that led somewhere else.
pub fn install() -> io::Result<()> {
    let (command, link) = carried().zip(link()).ok_or(io::ErrorKind::NotFound)?;
    if let Some(folder) = link.parent() {
        fs::create_dir_all(folder)?;
    }
    if link.is_symlink() {
        fs::remove_file(&link)?;
    }
    symlink(command, link)
}
