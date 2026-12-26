//! The `lihua` command that comes with the app, and what makes assistants on
//! this computer find it.

#[cfg(unix)]
use std::os::unix::fs::symlink;
#[cfg(windows)]
use std::os::windows::fs::symlink_file as symlink;
use std::{env, fs, io, path::PathBuf, process};

use serde_json::{Value, json};

/// Where the command is in the app. One run from its source has none.
fn carried() -> Option<PathBuf> {
    let app = env::current_exe().ok()?;
    let assets = if cfg!(target_os = "macos") { "../Resources/nsh/assets" } else { "nsh/assets" };
    app.parent()?.join(assets).join("bin/lihua").canonicalize().ok()
}

fn link() -> Option<PathBuf> {
    Some(PathBuf::from(env::var_os("HOME")?).join(".local/bin/lihua"))
}

/// Where the command is once it is installed, and whether it is. `None` when
/// the app has none.
pub fn place() -> Option<Value> {
    let (command, link) = carried().zip(link())?;
    Some(json!({ "installed": link.canonicalize().is_ok_and(|there| there == command), "path": link }))
}

/// Makes the link, in place of one that led somewhere else, and has the
/// command write down for the assistants how it is used.
pub fn install() -> io::Result<()> {
    let (command, link) = carried().zip(link()).ok_or(io::ErrorKind::NotFound)?;
    if let Some(folder) = link.parent() {
        fs::create_dir_all(folder)?;
    }
    if link.is_symlink() {
        fs::remove_file(&link)?;
    }
    symlink(&command, link)?;
    let told = process::Command::new(command).args(["skill", "install"]).output()?;
    if told.status.success() { Ok(()) } else { Err(io::Error::other(String::from_utf8_lossy(&told.stderr).trim())) }
}
