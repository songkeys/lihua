//! The folders of a mailbox at Microsoft. Each has an id that stays the same
//! whatever it is called, and one that lists and stores go by here.

use std::collections::{HashMap, HashSet};

use lihua_core::{Role, store::ListEntry};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    Graph,
    client::{Ask, Page},
};
use crate::{
    net::{Error, Result},
    service::Opened,
};

/// The folder that all others are in.
const ROOT: &str = "msgfolderroot";
/// Those that every mailbox has, by the names that Microsoft has for them in every
/// language, and what is in them. In the last ones that is no mail, or none that has
/// come.
const KNOWN: [(&str, Role); 10] = [
    (ROOT, Role::Other),
    ("inbox", Role::Inbox),
    ("sentitems", Role::Sent),
    ("drafts", Role::Drafts),
    ("archive", Role::Archive),
    ("junkemail", Role::Spam),
    ("deleteditems", Role::Trash),
    ("outbox", Role::Other),
    ("conversationhistory", Role::Other),
    ("syncissues", Role::Other),
];

/// What Microsoft says about a folder.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Listing {
    pub id: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    parent_folder_id: String,
    #[serde(default)]
    total_item_count: u32,
    #[serde(default)]
    unread_item_count: u32,
    #[serde(default)]
    is_hidden: bool,
}

/// All folders, as they were when somebody last asked.
#[derive(Default)]
pub(super) struct Folders {
    all: Vec<Listing>,
    /// The ids of those that every mailbox has, by Microsoft's names for them.
    known: HashMap<&'static str, String>,
}

impl Folders {
    fn get(&self, id: &str) -> Option<&Listing> {
        self.all.iter().find(|folder| folder.id == id)
    }

    /// A folder and those that it is in, from the inside.
    fn above<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a Listing> {
        std::iter::successors(self.get(id), |folder| self.get(&folder.parent_folder_id))
    }

    /// What the user calls it, with those that it is in.
    fn path(&self, id: &str) -> String {
        let mut names: Vec<_> = self.above(id).map(|folder| &*folder.display_name).collect();
        names.reverse();
        names.join("/")
    }

    fn at(&self, path: &str) -> Option<&str> {
        self.all.iter().map(|folder| &*folder.id).find(|id| self.path(id) == path)
    }

    pub fn is(&self, id: &str, name: &str) -> bool {
        self.known.get(name).is_some_and(|known| known == id)
    }

    /// Whether what is in it is no mail that anybody wants to see.
    fn is_aside(&self, id: &str) -> bool {
        let aside = ["outbox", "conversationhistory", "syncissues"];
        self.above(id).any(|folder| folder.is_hidden || aside.iter().any(|name| self.is(&folder.id, name)))
    }

    fn role(&self, folder: &Listing) -> Role {
        let known = KNOWN.iter().find(|(name, _)| self.is(&folder.id, name));
        // Not every mailbox has its archive from the beginning, and then it is the
        // one that Lihua has made.
        let is_archive =
            || !self.known.contains_key("archive") && folder.display_name == "Archive" && self.is_at_top(folder);
        known.map(|(_, role)| *role).unwrap_or_else(|| if is_archive() { Role::Archive } else { Role::Other })
    }

    fn is_at_top(&self, folder: &Listing) -> bool {
        self.is(&folder.parent_folder_id, ROOT)
    }

    pub fn status(&self, id: &str) -> Opened {
        let folder = self.get(id);
        let [exists, unread] =
            [folder.map(|folder| folder.total_item_count), folder.map(|folder| folder.unread_item_count)]
                .map(Option::unwrap_or_default);
        // Its names never change what they mean.
        Opened { uid_validity: 1, exists, unread, ..Opened::default() }
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.all.iter().map(|folder| &*folder.id)
    }

    pub fn entries(&self) -> Vec<ListEntry> {
        let shown = self.all.iter().filter(|folder| !self.is_aside(&folder.id));
        let entry = |folder: &Listing| {
            let role = self.role(folder);
            let path = (role == Role::Other).then(|| self.path(&folder.id));
            ListEntry { name: folder.id.clone(), role, folder: path }
        };
        shown.map(entry).collect()
    }

    /// Those that are in this one, all the way down.
    pub fn inside(&self, id: &str) -> Vec<String> {
        let inside = |other: &&str| *other != id && self.above(other).any(|folder| folder.id == id);
        self.ids().filter(inside).map(str::to_owned).collect()
    }
}

impl Graph<'_> {
    pub(super) async fn ask_for_folders(&mut self) -> Result<()> {
        let fields = "displayName,parentFolderId,totalItemCount,unreadItemCount,isHidden";
        // It is the only list that has those in others too.
        let mut next = Some(format!("/me/mailFolders/delta?$select={fields}"));
        let mut all: Vec<Listing> = vec![];
        while let Some(path) = next {
            let Page { entries, next: more, .. } = self.client.page(&path, 200).await?;
            all.extend(entries);
            next = more;
        }
        let before: HashSet<&str> = self.folders.ids().collect();
        if all.iter().any(|folder| !before.contains(&*folder.id)) {
            let ask = |(name, _)| Ask::get(format!("/me/mailFolders/{name}?$select=id"));
            let answers = self.client.all(&KNOWN.map(ask)).await?;
            let mut known = HashMap::new();
            for ((name, _), answer) in KNOWN.iter().zip(answers) {
                match answer {
                    Err(no) if !no.is_gone() => return Err(no.into()),
                    answer => known.extend(answer.ok().and_then(|folder| Some((*name, folder["id"].as_str()?.into())))),
                }
            }
            self.folders.known = known;
        }
        self.folders.all = all;
        Ok(())
    }

    /// The folder in which this one is to be, which is made if there is none, and
    /// its own name.
    async fn prepare<'p>(&self, path: &'p str) -> Result<(String, &'p str)> {
        // Names may have a slash in them as well.
        let is_there = |(at, _): (usize, _)| Some((self.folders.at(&path[..at])?, &path[at + 1..]));
        let (parent, rest) = path.rmatch_indices('/').find_map(is_there).unwrap_or((ROOT, path));
        let (mut parent, mut names) = (parent.to_owned(), rest.split('/'));
        let name = names.next_back().unwrap_or_default();
        for name in names {
            parent = self.put(&parent, name).await?;
        }
        Ok((parent, name))
    }

    async fn put(&self, parent: &str, name: &str) -> Result<String> {
        let path = format!("/me/mailFolders/{parent}/childFolders");
        let made: Listing = self.client.post(&path, &json!({ "displayName": name })).await?;
        Ok(made.id)
    }

    pub(super) async fn make_folder(&self, path: &str) -> Result<String> {
        let (parent, name) = self.prepare(path).await?;
        self.put(&parent, name).await
    }

    pub(super) async fn rename_folder(&self, id: &str, path: &str) -> Result<()> {
        let (parent, name) = self.prepare(path).await?;
        let Some(folder) = self.folders.get(id) else { return Err(Error::Gone) };
        let is_there = parent == folder.parent_folder_id || parent == ROOT && self.folders.is_at_top(folder);
        if !is_there {
            let to = json!({ "destinationId": parent });
            let _: Value = self.client.post(&format!("/me/mailFolders/{id}/move"), &to).await?;
        }
        if name != folder.display_name {
            let request = self.client.request(Method::PATCH, &format!("/me/mailFolders/{id}"));
            let _: Value = self.client.ask(request.json(&json!({ "displayName": name }))).await?;
        }
        Ok(())
    }

    pub(super) fn folder_at(&self, path: &str) -> Option<String> {
        self.folders.at(path).map(str::to_owned)
    }
}
