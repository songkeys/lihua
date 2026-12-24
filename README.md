<p align="center"><img src="assets/icon.svg" width="120" alt=""></p>
<h1 align="center">Lihua</h1>
<p align="center">A mail client you share with your agents</p>
<p align="center">English · <a href="README.zh-CN.md">中文</a></p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/inbox-dark.png">
  <img src="docs/images/inbox-light.png" alt="Lihua's inbox: letters from people on top, mail from machines folded into one row, and an open letter with a reply an agent drafted">
</picture>

All your mailboxes come together in one inbox, and a letter is in one of three places: Inbox, Later or Done. Deal with it and it is out of sight.

Agents work on the same mail through the `lihua` command. Claude Code, Codex or anything else that runs commands or speaks MCP can read, sort and draft for you. You decide how far they may go, everything they do can be undone, and nothing is sent in your name until you say so.

The name: for decades every Chinese student has written letters for a boy called Li Hua, because the English exam always begins "Suppose you are Li Hua". Now Lihua writes the letters, and you approve them. It is also how you say 狸花, the tabby cat.

## What it does

- **People first.** Letters from people are on top. Newsletters, receipts and notices share one row at the bottom, and one press finishes them all. Sign-in codes are there to copy.
- **New senders wait** until you let them in, or don't.
- **Later** brings a letter back on the day you choose, or sooner if someone writes.
- **Letters that read well.** All mail is set in the same type at a comfortable width. The sender's own layout is one click away; it runs no scripts, and loads pictures from the internet only when you ask.
- **Writing** with formatting and attachments, now or on Friday at three, and a few seconds to take a sent letter back. An answer leaves from the address its letter came to.
- **Search** through everything: `from:lin has:file newer_than:30d`. The mail you already have comes in the background, the newest first.
- **Keys** for all of it, and ⌘K for what you don't use every day. On a touchpad, two fingers push a letter aside: to the right and it's done, to the left and it comes back later.
- English and Chinese, light and dark.

## Status

It is young, and runs on macOS. It signs in with IMAP and SMTP, which covers Gmail, iCloud, Fastmail, Yahoo, QQ Mail, 163 and most others, with a password you make for it on the service's website. Sync and sending are tested against real server software and against stand-ins for Gmail and QQ Mail, but not yet with a real account at any of these services, so keep your other client around.

What is missing:

- Outlook.com and Microsoft 365, which let apps in only through a sign-in page of their own
- Windows and Linux. All tests pass on both, the app's own included, but nobody has looked at its windows there yet
- a download; for now you build it yourself
- phones
- folders of your own. Lihua shows the inbox, the archive and what you have sent
- the official server, for those who don't want to run their own. The app lists it as coming soon
- moving mail you already have in Lihua to a server. For now you remove the accounts and add them again there
- opening `mailto:` links from other apps, which [Native Shell](https://nsh.dev), the framework it is built with, does not offer yet

## Try it

You need macOS 14 or later, [nsh](https://nsh.dev) 0.11 and [Rust](https://rustup.rs).

```sh
git clone https://github.com/songkeys/lihua
cd lihua
scripts/package.sh --run
```

This builds `.nsh/out/Lihua.app` and opens it. The first build takes a few minutes. The welcome page has a sample mailbox, so you can look around without an account.

## Working with an agent

Settings › Agents installs the `lihua` command. Then show your agent how to use it:

```sh
lihua skill install                  # Claude Code, Codex and others that read skills
claude mcp add lihua -- lihua mcp    # or over MCP
```

After that, ask it what needs you today, or to tell Tom that Thursday works. What it writes waits for you in the app: send it, change it, or send it back with a word on what to change.

| Level | What agents may do |
| --- | --- |
| Read | read and search |
| Read and sort | also file mail and leave mailing lists |
| Read, sort and draft | also write letters, which wait for your word |
| Send as well | also send by themselves to people you have written to from the same account |

Read, sort and draft is where it starts. Each account can have a lower level of its own, and one switch turns all agents off.

These levels keep an honest agent within what you allowed, and keep a letter that talks it into something from doing lasting harm through Lihua. They are not a sandbox: a program that runs as you could read the mail on your disk directly.

## A server of your own

On its own, Lihua gets mail and sends letters while it is open. A server does that with your computer off, keeps all your devices the same, and lets agents work there directly. It comes with the `lihua` command:

```sh
cargo install --path crates/lihua-cli
lihua server run    # at 127.0.0.1:8420; the first time it prints an invitation
```

It speaks plain HTTP, so put something in front of it that speaks HTTPS, such as Caddy or `tailscale serve`. Then add your first account in the app, choose "Your own server" and type its address. Settings › Devices links the next device.

The server keeps what letters say, and their files, for 30 days; `--keep` changes that. Of older ones it knows who wrote, when and about what. Your devices have all of it.

This part is new. It has been tried with test mailboxes and on one computer, not yet over the internet.

## Your mail stays yours

Mail is in a SQLite database on your computer and goes straight between it and your mail server, with the passwords in the system keychain. If you choose a server, that has your passwords and the letters of the last 30 days, and whoever runs it can read your mail. Nothing goes through a server of ours, there is no sign-up and no telemetry.

## Working on it

```sh
nsh run                                    # the app, reloading as you edit
cargo test --workspace                     # the store, mail formats, sync and the command
LIHUA_DATA_DIR=$(mktemp -d) nsh test       # the app together with its engine
```

- `crates/lihua-core`: the local store, reading and writing mail, search, and the rules agents work under
- `crates/lihua-sync`: IMAP, SMTP and the keychain, and following a server
- `crates/lihua-server`: the server, which looks after many people's mail while their devices are off
- `crates/lihua-cli`: the `lihua` command, and the MCP server
- `ext/lihua-native`: the engine as a module the app calls
- `App.tsx`, `src`, `components`, `windows`, `ui`: the app

[Architecture](docs/ARCHITECTURE.md) says how the parts work together, and [Design](docs/DESIGN.md) why it looks the way it does.

## License

Lihua is under the [Apache License 2.0](LICENSE). The icons in `assets/icons` come from [Lucide](https://lucide.dev) and keep [its license](assets/icons/LICENSE).
