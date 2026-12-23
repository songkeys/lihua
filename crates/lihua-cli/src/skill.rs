//! What agents read to learn the command.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

pub const SKILL: &str = include_str!("skill.md");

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
        fs::write(&file, SKILL)?;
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
