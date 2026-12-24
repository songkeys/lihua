//! What mail programs put before a subject, in the languages they speak.

/// For a letter that answers another: "Re:".
const ANSWERS: [&str; 16] =
    ["re", "r", "aw", "sv", "antw", "res", "rif", "odp", "vá", "ynt", "απ", "回复", "回覆", "答复", "答覆", "답장"];
/// For one that passes another on: "Fwd:".
const FORWARDS: [&str; 17] =
    ["fwd", "fw", "i", "wg", "tr", "rv", "enc", "vs", "vb", "vl", "pd", "i̇lt", "πρθ", "转发", "轉寄", "轉發", "전달"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prefix {
    Answer,
    Forward,
}

/// What the first of them says, and the subject without any.
pub fn read(subject: &str) -> (Option<Prefix>, &str) {
    let (mut first, mut rest) = (None, subject.trim());
    while let Some((word, after)) = rest.split_once([':', '：']) {
        // Some count: "Re[2]:".
        let word = word.split('[').next().unwrap_or(word).trim_end().to_lowercase();
        let prefix = match &*word {
            word if ANSWERS.contains(&word) => Prefix::Answer,
            word if FORWARDS.contains(&word) => Prefix::Forward,
            _ => break,
        };
        first = first.or(Some(prefix));
        rest = after.trim_start();
    }
    (first, rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_come_off_in_any_language() {
        for subject in ["Re: Lunch", "RE : Lunch", "Re[2]: Lunch", "AW: WG: Lunch", "回复：Re:Lunch", "답장: Lunch"]
        {
            assert_eq!(read(subject), (Some(Prefix::Answer), "Lunch"), "{subject}");
        }
        for subject in ["Fwd: Lunch", "FW: RE: Lunch", "转发：Lunch", "İLT: Lunch"] {
            assert_eq!(read(subject), (Some(Prefix::Forward), "Lunch"), "{subject}");
        }
        assert_eq!(read("Lunch: where? Re: Friday"), (None, "Lunch: where? Re: Friday"));
    }
}
