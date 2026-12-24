# Architecture

One SQLite database on the user's machine holds the mail. The app, the `lihua` command and the MCP server all open it through `lihua-core`, so they see the same mail, obey the same rules and write the same log. When one of them changes something, the others notice within a moment and show it.

```
  app (TypeScript, Native Shell)      lihua (command line, MCP)
        │ ext/lihua-native                  │
        ├──────────── lihua-core ───────────┤   store, search, messages, rules
        └──────────── lihua-sync ───────────┘   IMAP, SMTP, keychain
```

## The store

**Conversations.** Messages are tied together by the ids in `Message-ID`, `In-Reply-To` and `References`, never by subject. Ids are derived from the mail itself, so rebuilding the database gives the same ones.

**Three places.** A conversation is in Inbox, Later or Done. Done archives it on the server, Later is Lihua's own and leaves the server alone, and a new message brings either back to Inbox. Mail from someone new waits in the screener, except codes and notices, which follow something the user just did.

**Done never hides unread mail.** Whoever changes a conversation says how many of its messages they saw (`thr_8k2m.4`). If more have come since, the change is refused.

**An account has addresses.** One to sign in with, and others its mail comes to. The first sync finds those in the mail the user has sent, and the settings can change them. An answer goes out from the address its letter came to, and nobody, agents included, can write from an address that is not on the list.

**What the server still has to hear.** The store compares where each message should be with where the server last had it, and keeps the difference in `wants`. Changing something twice leaves one row, and undoing it in time leaves none. What the user did here wins over what the server says until the server has heard of it.

**Commands.** Whatever the app, the command line or an agent wants changed is a command (`store::Command`) with an id of its own, and one function carries it out. If it cannot be done, nothing of it stays. The ids of what it makes come from the command's own, so the same command on the same mail gives the same result anywhere.

**A draft has versions.** Every change gives it a new one, and whoever changes, sends or discards a draft names the version they had before them. If that is no longer the latest, they are refused and can look again. What the user writes is never lost that way: it becomes a draft of its own.

**Files go by id.** What is attached to a draft is copied into the store first, so what was attached is what is sent.

**The log.** Every change is written down with who made it, why, and how things were before and after. Undo puts back each part that nobody has changed since.

## In step with the mail server

One process looks after a store at a time: the app while it runs, otherwise the `lihua` command for as long as it takes. A lock on `sync.lock` says who.

Each account has one IMAP connection, which goes round in a loop. It tells the server what is in `wants`, looks at the mailboxes that are due, downloads what is new with the newest first, and then waits for the server to speak up (IDLE) or for something to change here. The first time it takes up to 5,000 messages from the inbox, and the last 90 days of Sent and Archive. Of a message over 1 MB only the beginning comes; the rest is fetched when somebody opens it.

Servers differ from the standards and from each other. Lihua asks for little, so that little can go wrong, and what it has to know about Gmail's labels, QQ Mail's late counting or NetEase's demand to be introduced stands next to the code that deals with it. A server that lists a message and then will not hand it over does not keep the others from coming.

Signing in takes an address and a password. The server is known by the address, or by who receives the domain's mail. Anyone on the way can forge that second answer, so it only chooses among the services listed in `providers.rs`; any other server has to answer under the domain's own name with a certificate the system trusts. Passwords are in the system's keychain, never in the database, and are only ever sent over an encrypted connection, unless the server is this machine.

## One store, several devices

A store can be a server's, and other stores can follow it. Then only the server deals with the mailboxes, and each device has a copy of everything but the text of letters and their files.

**The server numbers what changes.** Every row that devices have too (`mirror.rs` lists them) has one entry in `changes`, with the number of its last change. Triggers write it, so no code can forget to. A device asks for what came after the number it knows and gets those rows as they are now. The first time it gets everything, in the order the app has use for it: the settings, what waits in the inbox, then the rest. Entries are never removed, so a device may stay away for as long as it likes. It starts over only when the server was put back from a backup.

**A device runs the same commands.** What the user does there is done to the copy at once, by the code the server will run, and waits in a queue. Whenever the server tells something new, the device takes its own changes back, puts in the server's, and does again what is still in the queue. An order leaves the queue once the server's changes show it. The server has the last word, and what it refuses is taken back. An order has an id and is carried out once, however often it is handed over.

This is the model [Replicache describes](https://doc.replicache.dev/concepts/how-it-works), and the taking back is what SQLite's documentation [proposes for undo](https://www.sqlite.org/undoredo.html). The engines there are to do it for us did not fit in December 2026: PowerSync, Electric and Zero sit on Postgres, Turso Sync is in beta and lets the last push win, and Syncular's server is written in TypeScript. Lihua's has to be a file and a program that anyone can run at home, and the same engine has to work on a computer without any server.

## Mail as text

Mail is hostile input. `body::Document` rebuilds a message from the structure it recognises (paragraphs, lists, quotes, links) and drops everything else, including text the sender hid. The reader and the agents get the same document, so nobody can write to an agent behind the user's back. The sender's own layout is available in a web view that runs no scripts and loads nothing from the network until the user allows it. The interface itself has no permission to use the network at all.

## Agents

An agent is a name with a level: read, triage, draft or send. Each account can set a lower limit of its own, and one switch turns all agents off. An agent's draft waits for the user's approval, unless the agent may send by itself and the user has written to every recipient from the same account before. The approval is for the version the user was looking at: if the agent rewrites the letter in the meantime, it stays where it is.

These rules keep an honest agent within what the user allowed, and a misled one from doing lasting harm through Lihua. They do not contain a hostile program running as the same user, which could read the database directly.

## Sending

A draft goes from editing to queued, waits out the time the user has to take it back, and is then sent once. Quitting ends that time early: the letter leaves first, then the app does, and a system that shuts down waits for both. The moment the server has taken it, that is written down, and only then is the letter filed. If the connection breaks while the server is taking it, nobody can know whether it went out, so it stops at "unsure" and the user decides. Neither Lihua nor an agent sends such a letter again.
