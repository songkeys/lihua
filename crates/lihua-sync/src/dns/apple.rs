//! macOS and iOS look up any record for an app. One that asks the name server by itself passes there for one that looks
//! for devices at home, where that server mostly stands, and the user has to say whether it may.

use std::{
    cell::{Cell, RefCell},
    ffi::{CString, c_char, c_int, c_void},
    ptr::null_mut,
    slice,
    time::Duration,
};

use simple_dns::{Packet, TYPE, rdata::RData};
use tokio::{
    io::{Interest, unix::AsyncFd},
    time::timeout,
};

/// `None` when there is no answer.
pub async fn ask(domain: &str, kind: TYPE) -> Option<Vec<RData<'static>>> {
    let domain = CString::new(domain).ok()?;
    let heard = Heard::default();
    let mut question = null_mut();
    let to = (&raw const heard).cast_mut().cast();
    // SAFETY: The name ends in a zero, and `heard` stays where it is for longer than the question.
    let error = unsafe {
        DNSServiceQueryRecord(&mut question, ALSO_NOTHING, 0, domain.as_ptr(), kind.into(), INTERNET, hear, to)
    };
    if error != 0 {
        return None;
    }
    let question = Question(question);
    // SAFETY: The question is open, and closes its socket with itself, after `socket` is gone.
    let socket =
        unsafe { AsyncFd::register_with_interest(DNSServiceRefSockFD(question.0), Interest::READABLE) }.ok()?;
    let answer = async {
        loop {
            if let Some(error) = heard.last.get() {
                return Some(error);
            }
            socket.readable().await.ok()?.clear_ready();
            // SAFETY: The question is open. This calls `hear` for all there is to read, and waits for nothing.
            if unsafe { DNSServiceProcessResult(question.0) } != 0 {
                return None;
            }
        }
    };
    match timeout(Duration::from_secs(6), answer).await.ok()?? {
        0 | NO_SUCH_NAME | NO_SUCH_RECORD => Some(heard.records.take()),
        _ => None,
    }
}

/// What has been said to a question.
#[derive(Default)]
struct Heard {
    records: RefCell<Vec<RData<'static>>>,
    /// Once nothing more is to come: 0, or why there is no record.
    last: Cell<Option<i32>>,
}

/// A question that is being asked.
struct Question(*mut c_void);

impl Drop for Question {
    fn drop(&mut self) {
        // SAFETY: It is open, and nobody uses it after this.
        unsafe { DNSServiceRefDeallocate(self.0) }
    }
}

unsafe extern "C" fn hear(
    _: *mut c_void,
    flags: u32,
    _: u32,
    error: i32,
    _: *const c_char,
    kind: u16,
    _: u16,
    length: u16,
    said: *const u8,
    _: u32,
    heard: *mut c_void,
) {
    // SAFETY: This is what `ask` handed over.
    let heard = unsafe { &*heard.cast::<Heard>() };
    if error == 0 {
        // SAFETY: The record lies there until this returns.
        heard.records.borrow_mut().extend(read(kind, unsafe { slice::from_raw_parts(said, length.into()) }));
    }
    // That a domain goes by another name is said before what there is under that one.
    if error != 0 || (flags & MORE_COMING == 0 && TYPE::from(kind) != TYPE::CNAME) {
        heard.last.set(Some(error));
    }
}

/// Reads a record as it stands in the answer of a name server.
fn read(kind: u16, said: &[u8]) -> Option<RData<'static>> {
    // An answer with this one record and no question.
    let mut answer = vec![0, 0, 0x80, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0];
    answer.extend(kind.to_be_bytes());
    answer.extend(INTERNET.to_be_bytes());
    answer.extend([0; 4]);
    answer.extend((said.len() as u16).to_be_bytes());
    answer.extend(said);
    Some(Packet::parse(&answer).ok()?.answers.pop()?.rdata.into_owned())
}

// From dns_sd.h.

const MORE_COMING: u32 = 0x1;
/// Has it say so when there is no such record. Otherwise it waits for one to appear.
const ALSO_NOTHING: u32 = 0x1000;
const INTERNET: u16 = 1;
const NO_SUCH_NAME: i32 = -65538;
const NO_SUCH_RECORD: i32 = -65554;

type Hear = unsafe extern "C" fn(*mut c_void, u32, u32, i32, *const c_char, u16, u16, u16, *const u8, u32, *mut c_void);

unsafe extern "C" {
    fn DNSServiceQueryRecord(
        question: *mut *mut c_void,
        flags: u32,
        interface: u32,
        name: *const c_char,
        kind: u16,
        class: u16,
        hear: Hear,
        to: *mut c_void,
    ) -> i32;
    fn DNSServiceRefSockFD(question: *mut c_void) -> c_int;
    fn DNSServiceProcessResult(question: *mut c_void) -> i32;
    fn DNSServiceRefDeallocate(question: *mut c_void);
}
