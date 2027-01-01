use rusqlite::{Connection, params};

use super::{Actor, Store, activity::READINGS, all, cap, one, settings};
use crate::{Agent, Error, Level, Result};

/// Whether `actor` may do something that takes `need`, in `account` or at all.
pub(super) fn check(db: &Connection, actor: &Actor, need: Level, account: Option<&str>) -> Result<()> {
    let Actor::Agent(name) = actor else { return Ok(()) };
    let settings = settings(db)?;
    if !settings.agents {
        return Err(Error::Refused(
            "the user has switched agents off in Lihua; ask them to switch them on in Settings › AI assistants".into(),
        ));
    }
    let own = one(db, "SELECT level FROM agents WHERE name = ?", [name], |r| r.get(0))?.unwrap_or(settings.agent_level);
    let (level, label) = match account {
        Some(id) => {
            let (level, label) = db.query_row("SELECT agent_level, label FROM accounts WHERE id = ?", [id], |r| {
                Ok((r.get(0)?, r.get::<_, String>(1)?))
            })?;
            (cap(own, level), Some(label))
        }
        None => (own, None),
    };
    if need <= level {
        return Ok(());
    }
    let place = label.filter(|_| level < own).map(|label| format!(" in {label}")).unwrap_or_default();
    Err(Error::Refused(format!(
        "{name} has the level \"{level}\"{place} and this takes \"{need}\"; the user can change it in Settings › AI assistants"
    )))
}

impl Store {
    /// Whether `actor` may do something that takes `need`. With an account,
    /// that account's own limit counts too.
    pub fn check(&self, actor: &Actor, need: Level, account_id: Option<&str>) -> Result<()> {
        check(&self.db, actor, need, account_id)
    }

    /// When an agent was last seen here, if it ever was.
    pub fn met(&self, name: &str) -> Result<Option<i64>> {
        one(&self.db, "SELECT last_seen FROM agents WHERE name = ?", [name], |r| r.get(0))
    }

    pub fn agents(&self) -> Result<Vec<Agent>> {
        let week_ago = crate::now() - 7 * 24 * 3_600_000;
        all(
            &self.db,
            &format!(
                "SELECT *, (SELECT count(*) FROM activity WHERE agent = name AND at > ? AND verb NOT IN {READINGS}) AS recent
                 FROM agents ORDER BY last_seen DESC"
            ),
            [week_ago],
            |r| {
                Ok(Agent {
                    name: r.get("name")?,
                    level: r.get("level")?,
                    last_seen: Some(r.get("last_seen")?).filter(|at| *at > 0),
                    recent: r.get("recent")?,
                })
            },
        )
    }
}

/// Notes that an agent is here, meeting it if it is new.
pub(super) fn meet(db: &Connection, name: &str) -> Result<()> {
    db.execute(
        "INSERT INTO agents (name, level, first_seen, last_seen) VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT DO UPDATE SET last_seen = ?3 WHERE last_seen < ?3 - 60000",
        params![name, settings(db)?.agent_level, crate::now()],
    )?;
    Ok(())
}

/// Says how far an agent may go, be it one that has never been here.
pub(super) fn set_level(db: &Connection, name: &str, level: Level) -> Result<()> {
    db.execute(
        "INSERT INTO agents (name, level, first_seen, last_seen) VALUES (?1, ?2, 0, 0)
         ON CONFLICT DO UPDATE SET level = ?2",
        params![name, level],
    )?;
    Ok(())
}

pub(super) fn forget(db: &Connection, name: &str) -> Result<()> {
    db.execute("DELETE FROM agents WHERE name = ?", [name])?;
    Ok(())
}
