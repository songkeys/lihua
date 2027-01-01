//! What can be asked of the store. The app, the command line, an agent and a
//! device far away all give the same commands, and only this carries them out.

use rusqlite::Connection;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use super::{
    Actor, Carried, Change, Reading, Store, ThreadRef, Write, activity, agents, device, drafts, folders, people,
    signatures, threads,
};
use crate::{Error, Kind, Level, Place, Result, ids, now};

/// Something to do. A draft is named by its version, never by its id: what
/// somebody had before them is what is changed, sent or thrown away.
// There is one of them at a time, so its size does not matter.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Command {
    /// An agent says that it is here, for the user to know of it.
    Meet,
    /// An agent says what it reads, for the same reason.
    Read {
        readings: Vec<Reading>,
    },
    /// Changes conversations, each on its own: one that cannot be changed
    /// says why and the others still are.
    Act {
        change: Change,
        threads: Vec<ThreadRef>,
        reason: Option<String>,
    },
    /// Empties Spam or Trash, in one account or in all of them. These
    /// conversations are deleted for good, unless something was added to them
    /// since, and so is what only the mail service has there.
    Empty {
        place: Place,
        account: Option<String>,
        threads: Vec<ThreadRef>,
    },
    /// Takes back one logged change (`act_…`), or all that a command did
    /// (`cmd_…`). What has changed again since is left alone and says so.
    Undo {
        id: String,
    },
    /// Lets a new sender in: their mail moves from the screener to the inbox.
    Welcome {
        address: String,
    },
    /// Turns a sender away: their mail is spam, now and from here on.
    Block {
        address: String,
    },
    /// Has what a sender writes come before all other mail, be it a person or
    /// a machine. Whoever is new is let in.
    Prioritize {
        address: String,
    },
    /// Has it lie among the other mail again.
    Deprioritize {
        address: String,
    },
    /// Says what a sender is, for the mail they have sent and will send.
    Sort {
        address: String,
        kind: Kind,
    },
    /// Writes a new draft, or one over the version `over`.
    Write {
        over: Option<String>,
        write: Write,
        /// What an agent says about it to the user.
        #[serde(default)]
        reason: Option<String>,
    },
    /// Sends a draft, now or at a time.
    Send {
        draft: String,
        at: Option<i64>,
        reason: Option<String>,
    },
    /// Says no to a draft that an agent left to the user. The agent reads why,
    /// and without a word there is nothing more to do.
    Decline {
        draft: String,
        feedback: String,
    },
    /// Takes such a no back.
    Reconsider {
        draft: String,
    },
    /// Takes back a draft that has not left yet.
    Unsend {
        draft: String,
    },
    Discard {
        draft: String,
    },
    AgentLevel {
        name: String,
        level: Level,
    },
    ForgetAgent {
        name: String,
    },
    /// Changes the settings that are named in `change`, and only those.
    SetSettings {
        change: Map<String, Value>,
    },
    /// The same for an account.
    UpdateAccount {
        id: String,
        change: Map<String, Value>,
    },
    /// Puts the accounts into this order. New letters leave from the first one.
    ArrangeAccounts {
        ids: Vec<String>,
    },
    /// Makes a folder in an account, unless there is one of that name.
    MakeFolder {
        account: String,
        name: String,
    },
    RenameFolder {
        account: String,
        folder: String,
        name: String,
    },
    /// Deletes a folder. The letters in it stay, and are done.
    DropFolder {
        account: String,
        folder: String,
    },
    /// Writes a new signature, or over the one with this `id`. All accounts have
    /// the first one from then on.
    WriteSignature {
        id: Option<String>,
        body: String,
        html: bool,
        files: Vec<Carried>,
    },
    DropSignature {
        id: String,
    },
    /// Forgets an account and its mail. The mail at its provider stays as it is.
    RemoveAccount {
        id: String,
    },
}

/// Who gives a command and when, and the id it goes by in the log.
#[derive(Clone, Debug, PartialEq)]
pub struct By {
    pub id: String,
    pub actor: Actor,
    pub at: i64,
}

impl By {
    pub fn now(actor: &Actor) -> By {
        By { id: ids::fresh("cmd"), actor: actor.clone(), at: now() }
    }
}

impl Store {
    /// Does what `actor` asks for, and gives what the command answers. Of one
    /// that cannot be done nothing stays.
    pub fn order<T: DeserializeOwned>(&mut self, actor: &Actor, command: Command) -> Result<T> {
        self.order_as(&By::now(actor), command)
    }

    /// The same under an id that is known beforehand.
    pub fn order_as<T: DeserializeOwned>(&mut self, by: &By, command: Command) -> Result<T> {
        let follows = self.follows;
        // Clearing a full inbox touches a good part of the file. With 128 MB of
        // room every page of that is read and written once.
        self.db.pragma_update(None, "cache_size", -131_072)?;
        let answer =
            self.write(|tx| if follows { device::preview(tx, by, &command) } else { carry_out(tx, by, &command) });
        self.db.pragma_update(None, "cache_size", -2_000)?;
        let answer = answer?;
        if matches!(command, Command::RemoveAccount { .. }) {
            // What stays for now goes when the engine starts the next time.
            let _ = self.clear_files();
        }
        Ok(serde_json::from_value(answer)?)
    }
}

pub(super) fn carry_out(db: &Connection, by: &By, command: &Command) -> Result<Value> {
    use Command as C;
    let for_the_user = matches!(
        command,
        C::Empty { .. }
            | C::Decline { .. }
            | C::Reconsider { .. }
            | C::AgentLevel { .. }
            | C::ForgetAgent { .. }
            | C::SetSettings { .. }
            | C::UpdateAccount { .. }
            | C::ArrangeAccounts { .. }
            | C::MakeFolder { .. }
            | C::RenameFolder { .. }
            | C::DropFolder { .. }
            | C::WriteSignature { .. }
            | C::DropSignature { .. }
            | C::RemoveAccount { .. }
    );
    if for_the_user && by.actor != Actor::User {
        return Err(Error::Refused("only the user can do this".into()));
    }
    match command {
        C::Meet => json(by.actor.agent().map_or(Ok(()), |name| agents::meet(db, name))?),
        C::Read { readings } => json(activity::read(db, by, readings)?),
        C::Act { change, threads, reason } => json(threads::act(db, by, change, threads, reason.as_deref())?),
        C::Empty { place, account, threads } => json(threads::empty(db, *place, account.as_deref(), threads)?),
        C::Undo { id } => json(activity::undo(db, by, id)?),
        C::Welcome { address } => json(people::welcome(db, by, address)?),
        C::Block { address } => json(people::block(db, by, address)?),
        C::Prioritize { address } => json(people::prioritize(db, by, address)?),
        C::Deprioritize { address } => json(people::deprioritize(db, by, address)?),
        C::Sort { address, kind } => json(people::sort(db, by, address, *kind)?),
        C::Write { over, write, reason } => json(drafts::write(db, by, over.as_deref(), write, reason.as_deref())?),
        C::Send { draft, at, reason } => json(drafts::send(db, by, draft, *at, reason.as_deref())?),
        C::Decline { draft, feedback } => json(drafts::decline(db, by, draft, feedback)?),
        C::Reconsider { draft } => json(drafts::reconsider(db, by, draft)?),
        C::Unsend { draft } => json(drafts::unsend(db, by, draft)?),
        C::Discard { draft } => json(drafts::discard(db, by, draft)?),
        C::AgentLevel { name, level } => json(agents::set_level(db, name, *level)?),
        C::ForgetAgent { name } => json(agents::forget(db, name)?),
        C::SetSettings { change } => json(super::set_settings(db, change)?),
        C::UpdateAccount { id, change } => json(super::update_account(db, by, id, change)?),
        C::ArrangeAccounts { ids } => json(super::arrange_accounts(db, ids)?),
        C::MakeFolder { account, name } => json(folders::make(db, account, name)?),
        C::RenameFolder { account, folder, name } => json(folders::rename(db, account, folder, name)?),
        C::DropFolder { account, folder } => json(folders::remove(db, account, folder)?),
        C::WriteSignature { id, body, html, files } => {
            json(signatures::write(db, by, id.as_deref(), body, *html, files)?)
        }
        C::DropSignature { id } => json(signatures::remove(db, id)?),
        C::RemoveAccount { id } => json(super::remove_account(db, id)?),
    }
}

fn json(answer: impl Serialize) -> Result<Value> {
    Ok(serde_json::to_value(answer)?)
}

/// `now` with what `change` names in place of its own.
pub(super) fn changed<T: Serialize + DeserializeOwned>(now: &T, change: &Map<String, Value>) -> Result<T> {
    let mut value = serde_json::to_value(now)?;
    if let Value::Object(fields) = &mut value {
        fields.extend(change.clone());
    }
    Ok(serde_json::from_value(value)?)
}
