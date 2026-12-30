//! What an engine does for a store with mail of its own.

use std::{collections::HashMap, fs, pin::pin, rc::Rc, time::Duration};

use lihua_core::{Draft, DraftState, Server};
use tokio::{
    task::{JoinHandle, spawn_local},
    time::{sleep, timeout},
};
use tracing::error;

use crate::{
    Beat, Machine, Shared, Work,
    account::{self, Signal},
    outbox,
};

/// A task that keeps each account in step, and one for each account that is
/// sending.
pub struct Accounts {
    shared: Rc<Shared>,
    accounts: HashMap<String, Worker>,
    sending: HashMap<String, JoinHandle<()>>,
    /// Whether an account may have changed.
    outdated: bool,
}

struct Worker {
    server: Server,
    signal: Rc<Signal>,
    task: JoinHandle<()>,
}

impl Accounts {
    pub fn new(shared: Rc<Shared>) -> Accounts {
        Accounts { shared, accounts: HashMap::new(), sending: HashMap::new(), outdated: true }
    }

    /// Starts and stops keeping accounts in step, as they come, change and go.
    fn follow(&mut self) -> lihua_core::Result<()> {
        let accounts = self.shared.store().accounts()?;
        let dir = self.shared.store().dir().to_owned();
        self.accounts.retain(|id, worker| {
            let account = accounts.iter().find(|account| account.id == *id);
            if account.is_none() {
                let _ = fs::remove_dir_all(outbox::folder(&dir, id));
            }
            let stays = account.is_some_and(|account| account.server.as_ref() == Some(&worker.server));
            if !stays {
                worker.task.abort();
            }
            stays && !worker.task.is_finished()
        });
        for account in accounts {
            let Some(server) = account.server.clone().filter(|_| !self.accounts.contains_key(&account.id)) else {
                continue;
            };
            let (id, signal) = (account.id.clone(), Rc::new(Signal::default()));
            let task = spawn_local(account::keep(self.shared.clone(), account, server.clone(), signal.clone()));
            self.accounts.insert(id, Worker { server, signal, task });
        }
        Ok(())
    }

    fn send_due(&mut self) -> lihua_core::Result<()> {
        let due = self.shared.store().due_drafts(lihua_core::now())?;
        for draft in due {
            if self.sending.get(&draft.account_id).is_some_and(|task| !task.is_finished()) {
                continue;
            }
            let account = self.shared.store().account(&draft.account_id)?;
            let shared = self.shared.clone();
            let signal = self.accounts.get(&account.id).map(|worker| worker.signal.clone());
            let task = spawn_local(async move {
                match outbox::send_due(&shared, &account).await {
                    Ok(true) => {
                        spawn_local(async move {
                            sleep(outbox::FILING).await;
                            signal.inspect(|signal| signal.refresh());
                        });
                    }
                    Ok(false) => {}
                    Err(error) => error!("{error}"),
                }
            });
            self.sending.insert(draft.account_id, task);
        }
        Ok(())
    }
}

impl Work for Accounts {
    fn tick(&mut self, beat: Beat) -> lihua_core::Result<()> {
        if beat.slept {
            self.accounts.drain().for_each(|(_, worker)| worker.task.abort());
        }
        self.outdated |= beat.slept || beat.written;
        if self.outdated {
            self.follow()?;
            self.accounts.values().for_each(|worker| worker.signal.changed());
            self.outdated = false;
        }
        self.send_due()
    }

    fn refresh(&mut self) {
        self.accounts.values().for_each(|worker| worker.signal.refresh());
    }

    /// When the user closes the app, nobody takes a letter back any more, so
    /// what waits for that goes now. Without a connection it stays in the
    /// queue. A server is back in a moment, and leaves the letters their time.
    /// One that is half way gets more of it: cut short, nobody could say
    /// whether it arrived. At last the mail service hears what else is new here,
    /// for the user may go on elsewhere.
    async fn stop(mut self) {
        if let Machine::Own = self.shared.machine {
            let hurried = self.shared.store().hurry_drafts();
            if let Err(error) = hurried.and_then(|()| self.send_due()) {
                error!("{error}");
            }
        }
        let mut sending = pin!(async {
            for task in self.sending.into_values() {
                let _ = task.await;
            }
        });
        let half_way = |draft: &Draft| draft.state == DraftState::Sending;
        if timeout(Duration::from_secs(10), &mut sending).await.is_err()
            && self.shared.store().drafts().is_ok_and(|drafts| drafts.iter().any(half_way))
        {
            let _ = timeout(Duration::from_secs(50), sending).await;
        }
        if let Machine::Own = self.shared.machine {
            let is_done = |id: &String| {
                let store = self.shared.store();
                Ok::<_, lihua_core::Error>(
                    store.wants(id)?.is_empty()
                        && store.folder_changes(id)?.is_empty()
                        && store.uncopied(id)?.is_empty()
                        && store.stale_copies(id)?.is_empty(),
                )
            };
            self.accounts.retain(|id, _| !is_done(id).unwrap_or(true));
            self.accounts.values().for_each(|worker| worker.signal.leave());
            let told = async {
                for worker in self.accounts.into_values() {
                    let _ = worker.task.await;
                }
            };
            let _ = timeout(Duration::from_secs(5), told).await;
        }
    }
}
