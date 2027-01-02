//! Windows looks up any record for an app, and hands it over with its parts taken apart.

use std::{ptr::null_mut, slice};

use simple_dns::{
    Name, TYPE,
    rdata::{MX, RData, TXT},
};
use tokio::task::spawn_blocking;
use windows_sys::Win32::{
    Foundation::{DNS_ERROR_RCODE_NAME_ERROR, DNS_INFO_NO_RECORDS, ERROR_SUCCESS},
    NetworkManagement::Dns::{
        DNS_QUERY_STANDARD, DNS_RECORDW, DNS_TYPE_MX, DNS_TYPE_TEXT, DnsFree, DnsFreeRecordList, DnsQuery_W,
    },
};

const NO_RECORDS: u32 = DNS_INFO_NO_RECORDS as u32;

/// `None` when there is no answer.
pub async fn ask(domain: &str, kind: TYPE) -> Option<Vec<RData<'static>>> {
    let domain: Vec<u16> = domain.encode_utf16().chain([0]).collect();
    spawn_blocking(move || {
        let mut first = null_mut();
        // SAFETY: The name ends in a zero.
        let error =
            unsafe { DnsQuery_W(domain.as_ptr(), kind.into(), DNS_QUERY_STANDARD, null_mut(), &mut first, null_mut()) };
        let mut records = vec![];
        let mut next = first.cast::<DNS_RECORDW>();
        while !next.is_null() {
            // SAFETY: This is the list that Windows has made, whose last record names no other.
            unsafe {
                records.extend(read(next));
                next = (*next).pNext;
            }
        }
        // SAFETY: Nothing of the list is used after this.
        unsafe { DnsFree(first.cast(), DnsFreeRecordList) };
        matches!(error, ERROR_SUCCESS | DNS_ERROR_RCODE_NAME_ERROR | NO_RECORDS).then_some(records)
    })
    .await
    .ok()?
}

/// Of the kinds that Lihua asks for.
///
/// # Safety
///
/// The record has to be as Windows made it.
unsafe fn read(record: *const DNS_RECORDW) -> Option<RData<'static>> {
    // SAFETY: The kind says which of the parts are there.
    unsafe {
        match (*record).wType {
            DNS_TYPE_MX => {
                let mail = (*record).Data.MX;
                let exchange = Name::new(&text(mail.pNameExchange)).ok()?.into_owned();
                Some(RData::MX(MX { preference: mail.wPreference, exchange }))
            }
            DNS_TYPE_TEXT => {
                // As many as it says, though the type names only the first.
                let parts = (&raw const (*record).Data.TXT.pStringArray).cast::<*const u16>();
                let parts = slice::from_raw_parts(parts, (*record).Data.TXT.dwStringCount as usize);
                let mut words = TXT::new();
                for &part in parts {
                    words = words.with_string(&text(part)).ok()?.into_owned();
                }
                Some(RData::TXT(words))
            }
            _ => None,
        }
    }
}

/// # Safety
///
/// It has to end in a zero.
unsafe fn text(start: *const u16) -> String {
    // SAFETY: Nothing behind the zero is read.
    unsafe {
        let length = (0..).take_while(|&at| *start.add(at) != 0).count();
        String::from_utf16_lossy(slice::from_raw_parts(start, length))
    }
}
