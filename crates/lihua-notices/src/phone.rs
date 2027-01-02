//! What only an iPhone has: a list of what was told, which Lihua keeps tidy, and a second program that tells in its place.
//! The two leave each other what they have to know in a folder that both get at.

use std::{
    collections::BTreeMap,
    fs, io,
    path::PathBuf,
    ptr::NonNull,
    sync::{Mutex, mpsc},
};

use block2::RcBlock;
use lihua_core::{
    notice::{Notice, Phrases, Span},
    now,
};
use objc2::rc::autoreleasepool;
use objc2_foundation::{
    NSArray, NSDate, NSDateIntervalFormatter, NSFileManager, NSLocale, NSNumber, NSString, NSTimeZone, ns_string,
};
use objc2_user_notifications::{UNNotification, UNUserNotificationCenter};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// One that the iPhone still shows.
pub struct Lying {
    /// The conversation it is about, or the letter that did not leave.
    pub id: String,
    /// When that came, as far as it could say.
    pub at: Option<i64>,
}

/// What still lies there. Not to be called on the main thread, which iOS may want for the answer.
pub fn lying() -> Vec<Lying> {
    let (tell, told) = mpsc::channel();
    autoreleasepool(|_| {
        let then = RcBlock::new(move |all: NonNull<NSArray<UNNotification>>| {
            // SAFETY: iOS keeps it for as long as this runs.
            let all = unsafe { all.as_ref() };
            let _ = tell.send(all.iter().map(|one| read_back(&one)).collect());
        });
        UNUserNotificationCenter::currentNotificationCenter().getDeliveredNotificationsWithCompletionHandler(&then);
    });
    told.recv().unwrap_or_default()
}

fn read_back(one: &UNNotification) -> Lying {
    let request = one.request();
    let at = request.content().userInfo().objectForKey(ns_string!("at"));
    let at = at.and_then(|at| at.downcast::<NSNumber>().ok()).map(|at| at.as_i64());
    Lying { id: request.identifier().to_string(), at }
}

pub fn take(ids: &[String]) {
    let ids = NSArray::from_retained_slice(&ids.iter().map(|id| NSString::from_str(id)).collect::<Vec<_>>());
    UNUserNotificationCenter::currentNotificationCenter().removeDeliveredNotificationsWithIdentifiers(&ids);
}

pub fn time(locale: &str, span: Span) -> String {
    autoreleasepool(|_| {
        let format = NSDateIntervalFormatter::new();
        format.setLocale(Some(&NSLocale::localeWithLocaleIdentifier(&NSString::from_str(locale))));
        format.setDateTemplate(Some(if span.days { ns_string!("EEEMMMd") } else { ns_string!("EEEMMMdjmm") }));
        if span.days {
            format.setTimeZone(Some(&NSTimeZone::timeZoneForSecondsFromGMT(0)));
        }
        let [from, to] = [span.from, span.to].map(|at| NSDate::dateWithTimeIntervalSince1970(at as f64 / 1000.0));
        format.stringFromDate_toDate(&from, &to).to_string()
    })
}

/// Whom to ask what there is once an iPhone was called, and in which words to tell of it. The app leaves this for the
/// program that iOS runs then, which gets at nothing else of Lihua's.
#[derive(Serialize, Deserialize)]
pub struct Source {
    /// The server that has the user's mail,
    pub server: String,
    /// and what lets this iPhone in there.
    pub token: String,
    pub phrases: Phrases,
}

const SOURCE: &str = "source.json";

impl Source {
    pub fn read() -> Option<Source> {
        read(SOURCE)
    }

    pub fn leave(&self) -> io::Result<()> {
        write(SOURCE, self)
    }

    /// Takes it back, with all that was told so.
    pub fn forget() {
        for name in [SOURCE, TOLD] {
            let _ = place(name).map(fs::remove_file);
        }
    }
}

/// What the server has said of something, which an iPhone has told without Lihua.
#[derive(Serialize, Deserialize)]
pub struct Said {
    pub notice: Notice,
    /// Since which change at the server that is so.
    pub change: i64,
}

const TOLD: &str = "told.json";
/// How long that is kept, in milliseconds. Lihua hears of it once it is open, or when the iPhone has it look for mail.
const KEPT: i64 = 7 * 24 * 3_600_000;

/// Notes that this was told. So Lihua does not say the same once it hears of it, and knows what it has not heard of yet.
pub fn note(notice: &Notice, change: i64) {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _alone = ONE_AT_A_TIME.lock();
    let mut told = told();
    told.retain(|_, said| said.notice.at > now() - KEPT);
    told.insert(notice.id.clone(), Said { notice: notice.clone(), change });
    let _ = write(TOLD, &told);
}

/// What was told so, by the ids.
pub fn told() -> BTreeMap<String, Said> {
    read(TOLD).unwrap_or_default()
}

fn read<T: DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_slice(&fs::read(place(name)?).ok()?).ok()
}

fn write(name: &str, what: &impl Serialize) -> io::Result<()> {
    let place = place(name).ok_or(io::ErrorKind::PermissionDenied)?;
    // Whole or not at all, since the other program may read it meanwhile.
    let fresh = place.with_extension("new");
    fs::write(&fresh, serde_json::to_vec(what)?)?;
    fs::rename(fresh, place)
}

/// Both programs get at this folder, and nobody else. There is none if Apple has not allowed that to Lihua.
fn place(name: &str) -> Option<PathBuf> {
    let group = ns_string!("group.io.github.songkeys.lihua");
    let folder = NSFileManager::defaultManager().containerURLForSecurityApplicationGroupIdentifier(group)?;
    Some(PathBuf::from(folder.path()?.to_string()).join(name))
}
