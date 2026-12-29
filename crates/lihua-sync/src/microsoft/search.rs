//! What Microsoft finds among letters whose words are not here.

use std::slice;

use jiff::Timestamp;
use lihua_core::store::{Named, Question, Says};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;
use serde_json::json;

use super::{
    Graph,
    client::Page,
    letters::{Said, end_of},
};
use crate::net::Result;

/// In seconds.
const DAY: i64 = 24 * 3600;
/// Of what it finds in somebody's own mailbox Microsoft names only so many, the
/// newest. Of a company's it names more.
const NAMED: usize = 275;
/// After so many nobody wants to know of any others.
const ENOUGH: usize = 1000;

impl Graph<'_> {
    /// Looks in all folders at once. Microsoft looks through all of a letter, also who
    /// is on it and its files, so what a letter has to say is asked for together. Of
    /// words that are in many letters each alone would lead only to the newest.
    pub async fn search(&self, question: &Question, found: &mut Vec<Named>) -> Result<()> {
        let all = Some(&*question.all).filter(|all| !all.is_empty());
        for these in all.into_iter().chain(question.others.iter().map(slice::from_ref)) {
            self.find(these, &question.mailboxes, found).await?;
        }
        Ok(())
    }

    /// Goes back from the newest message that may say all of these until enough are
    /// found that are in these mailboxes.
    async fn find(&self, these: &[(usize, Says)], among: &[(i64, u32, u32)], found: &mut Vec<Named>) -> Result<()> {
        let words: Vec<_> = these.iter().map(|(_, says)| keywords(says)).collect();
        let words = words.join(" AND ");
        let first = among.iter().map(|(_, first, _)| i64::from(*first)).min();
        let last = among.iter().map(|(_, _, last)| i64::from(*last)).max();
        let (Some(first), Some(mut last), mut count) = (first, last, 0) else { return Ok(()) };
        // A uid is the second in which its message came, or one soon after.
        let since = Timestamp::from_second(first - DAY).unwrap_or_default();
        loop {
            let page = self.newest(&format!("received>={since} AND received<{} AND {words}", end_of(last))).await?;
            let names = self.names_of(&page).await?;
            let names: Vec<_> = names.iter().map(|name| &**name).collect();
            for (id, first, last) in among {
                let known = self.shared.store().by_name(*id, Some(&names))?;
                let uids = known.into_values().map(|(uid, _)| uid).filter(|uid| (first..=last).contains(&uid));
                let uids: Vec<_> = uids.collect();
                count += uids.len();
                let named =
                    |(number, _): &(usize, Says)| Named { number: *number, mailbox_id: *id, uids: uids.clone() };
                found.extend(these.iter().map(named));
            }
            match page.last().and_then(Said::second) {
                Some(oldest) if page.len() >= NAMED && count < ENOUGH => last = oldest.min(last - 1),
                _ => return Ok(()),
            }
        }
    }

    async fn newest(&self, words: &str) -> Result<Vec<Said>> {
        let words = format!("\"{}\"", words.replace('"', "\\\""));
        let words = utf8_percent_encode(&words, NON_ALPHANUMERIC);
        let mut next = Some(format!("/me/messages?$select=receivedDateTime&$top=1000&$search={words}"));
        let mut found = vec![];
        while let Some(path) = next {
            let page: Page<Said> = self.client.part(&path, "odata.maxpagesize=1000").await?;
            found.extend(page.entries);
            next = page.next;
        }
        Ok(found)
    }

    /// What these messages are called here. A search gives them other names, which
    /// change when they move, and pays no heed to being asked for those that stay.
    async fn names_of(&self, found: &[Said]) -> Result<Vec<String>> {
        #[derive(Deserialize)]
        struct Names {
            value: Vec<Name>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Name {
            target_id: Option<String>,
        }
        if found.is_empty() {
            return Ok(vec![]);
        }
        let theirs: Vec<_> = found.iter().map(|message| &message.id).collect();
        let ask = json!({ "inputIds": theirs, "sourceIdType": "restId", "targetIdType": "restImmutableEntryId" });
        let Names { value } = self.client.post("/me/translateExchangeIds", &ask).await?;
        Ok(value.into_iter().filter_map(|name| name.target_id).collect())
    }
}

/// What to look for, the way one writes it in Outlook's own search.
fn keywords(says: &Says) -> String {
    let all = |all: &[Says], between| all.iter().map(keywords).collect::<Vec<_>>().join(between);
    match says {
        Says::This { words, begins } => {
            format!("\"{}{}\"", words.replace(['"', '\\'], " "), if *begins { "*" } else { "" })
        }
        Says::All(these) => format!("({})", all(these, " AND ")),
        Says::Any(these) => format!("({})", all(these, " OR ")),
    }
}
