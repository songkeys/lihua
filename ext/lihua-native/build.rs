//! Compiles the Java that Lihua has for Android. NSH packs what it finds under
//! `[package.metadata.nsh.android]`, so it goes to where that says.

use std::{
    env,
    error::Error,
    fs::{self, File},
    path::{Path, PathBuf},
    process::Command,
    time::SystemTime,
};

const JAR: &str = "target/lihua.jar";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=android");
    if env::var("CARGO_CFG_TARGET_OS")? != "android" {
        return Ok(());
    }
    println!("cargo:rerun-if-changed={JAR}");
    let sources = fs::read_dir("android")?.map(|file| Ok(file?.path())).collect::<Result<Vec<_>, std::io::Error>>()?;
    let classes = Path::new(&env::var("OUT_DIR")?).join("classes");
    // A class that is no more would go along otherwise.
    let _ = fs::remove_dir_all(&classes);
    let mut javac = tool("javac");
    javac.args(["--release", "11", "-encoding", "UTF-8", "-Xlint:-options", "-classpath"]).arg(android_jar()?);
    run(javac.arg("-d").arg(&classes).args(sources))?;
    fs::create_dir_all("target")?;
    run(tool("jar").args(["cfM", JAR, "-C"]).arg(&classes).arg("."))?;
    // Cargo would run this again each time for a file that is newer than its last run.
    File::options().write(true).open(JAR)?.set_modified(SystemTime::UNIX_EPOCH)?;
    Ok(())
}

/// What there is of Android to compile with, from the newest platform that is
/// installed where NSH looks for it too.
fn android_jar() -> Result<PathBuf, Box<dyn Error>> {
    let given = ["ANDROID_HOME", "ANDROID_SDK_ROOT"].into_iter().filter_map(env::var_os).map(PathBuf::from);
    let home = env::home_dir().unwrap_or_default();
    let usual = ["Library/Android/sdk", "Android/Sdk", "AppData/Local/Android/Sdk"].map(|dir| home.join(dir));
    let sdk =
        given.chain(usual).find(|sdk| sdk.join("platforms").is_dir()).ok_or("the Android SDK is not installed")?;
    let level = |dir: &PathBuf| dir.file_name()?.to_str()?.strip_prefix("android-")?.parse::<f32>().ok();
    let platforms = fs::read_dir(sdk.join("platforms"))?.filter_map(|dir| Some(dir.ok()?.path()));
    let newest = platforms.filter(|dir| level(dir).is_some()).max_by(|a, b| level(a).partial_cmp(&level(b)).unwrap());
    Ok(newest.ok_or("the Android SDK has no platform")?.join("android.jar"))
}

fn tool(name: &str) -> Command {
    match env::var_os("JAVA_HOME") {
        Some(java) => Command::new(Path::new(&java).join("bin").join(name)),
        None => Command::new(name),
    }
}

fn run(command: &mut Command) -> Result<(), Box<dyn Error>> {
    let status = command.status().map_err(|error| format!("{command:?}: {error}. Is a JDK installed?"))?;
    if status.success() { Ok(()) } else { Err(format!("{command:?} failed").into()) }
}
