//! Ids that say what they name (`thr_`, `msg_`, `drf_`, …) and stay short
//! enough to read out.

use std::hash::{BuildHasher, Hasher, RandomState};

use sha2::{Digest, Sha256};

/// Crockford's base 32: no i, l, o or u to misread.
const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

/// The id of something mail itself identifies. It comes out the same after
/// the database is rebuilt, so ids an agent wrote down keep working.
pub fn derived(prefix: &str, parts: &[&str]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part.as_bytes());
        hash.update([0]);
    }
    encode(prefix, &hash.finalize())
}

/// A new id, for what Lihua makes itself.
pub fn fresh(prefix: &str) -> String {
    let random = [RandomState::new().hash_one(0), RandomState::new().build_hasher().finish()];
    encode(prefix, &Sha256::digest(random.map(u64::to_le_bytes).concat()))
}

/// Random bytes as characters that are easy to read out: five bits of each.
pub fn spelled(bytes: &[u8]) -> String {
    bytes.iter().map(|b| ALPHABET[(b & 31) as usize] as char).collect()
}

/// Whether `text` could be an id. Whatever else it is, it names no other folder.
pub fn is_id(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn encode(prefix: &str, bytes: &[u8]) -> String {
    format!("{prefix}_{}", spelled(&bytes[..12]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived_ids_repeat_and_fresh_ones_do_not() {
        assert_eq!(derived("msg", &["a", "b"]), derived("msg", &["a", "b"]));
        assert_ne!(derived("msg", &["ab", ""]), derived("msg", &["a", "b"]));
        assert_ne!(fresh("drf"), fresh("drf"));
        assert_eq!(fresh("drf").len(), 16);
    }
}
