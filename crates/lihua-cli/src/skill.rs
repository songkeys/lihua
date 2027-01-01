//! What agents read to learn the command.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

/// All that they have to know.
pub const GUIDE: &str = include_str!("guide.md");

/// What lies in their folders for skills. It only says when to use the command and has them ask it for the guide, so
/// that they never read one that is older than the command. On Windows that has no link in the user's folder, so there
/// it says where the command itself is.
fn skill() -> String {
    let skill = include_str!("skill.md");
    match env::current_exe() {
        Ok(command) if cfg!(windows) => skill.replace("~/.local/bin/lihua", &command.display().to_string()),
        _ => skill.to_owned(),
    }
}

/// Writes the skill to `folder`, or to where agents on this computer look
/// for theirs. Says where it is now.
pub fn install(folder: Option<&Path>) -> io::Result<Vec<PathBuf>> {
    let folders = match folder {
        Some(folder) => vec![folder.to_owned()],
        None => usual().ok_or_else(|| io::Error::other("this user has no home folder; say where with --to"))?,
    };
    let write = |folder: PathBuf| {
        let file = folder.join("lihua").join("SKILL.md");
        fs::create_dir_all(folder.join("lihua"))?;
        fs::write(&file, skill())?;
        Ok(file)
    };
    folders.into_iter().map(write).collect()
}

/// Claude Code has a folder of its own; the others share one.
fn usual() -> Option<Vec<PathBuf>> {
    let home = directories::BaseDirs::new()?.home_dir().to_owned();
    let claude = env::var_os("CLAUDE_CONFIG_DIR").filter(|dir| !dir.is_empty());
    let claude = claude.map_or_else(|| home.join(".claude"), PathBuf::from);
    Some(vec![claude.join("skills"), home.join(".agents").join("skills")])
}
