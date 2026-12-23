# Architecture

One SQLite database on the user's machine holds the mail. The app, the `lihua` command and the MCP server all open it through `lihua-core`, so they see the same mail, obey the same rules and write the same log.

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

**What the server still has to hear.** The store compares where each message should be with where the server last had it, and keeps the difference in `wants`. Changing something twice leaves one row, and undoing it in time leaves none. What the user did here wins over what the server says until the server has heard of it.

**The log.** Every change is written down with who made it, why, and how things were before and after. Undo puts back each part that nobody has changed since.

## Mail as text

Mail is hostile input. `body::Document` rebuilds a message from the structure it recognises (paragraphs, lists, quotes, links) and drops everything else, including text the sender hid. The reader and the agents get the same document, so nobody can write to an agent behind the user's back. The sender's own layout is available in a web view that runs no scripts and loads nothing from the network until the user allows it.

## Agents

An agent is a name with a level: read, triage, draft or send. Each account can set a lower limit of its own, and one switch turns all agents off. An agent's draft waits for the user's approval, unless the agent may send by itself and the user has written to every recipient before.

These rules keep an honest agent within what the user allowed, and a misled one from doing lasting harm through Lihua. They do not contain a hostile program running as the same user, which could read the database directly.

## Sending

A draft goes from editing to queued, waits out the time the user has to take it back, and is then sent once. If the connection breaks while the server is taking it, nobody can know whether it went out, so it stops at "unsure" and the user decides. Lihua never sends such a message again by itself.
