<p align="center"><img src="assets/icon.svg" width="120" alt=""></p>
<h1 align="center">Lihua</h1>
<p align="center">A mail client you share with your agents</p>
<p align="center">English · <a href="README.zh-CN.md">中文</a></p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/inbox-dark.webp">
  <img src="docs/images/inbox-light.webp" alt="Lihua's window: a narrow rail with every place a letter can be in, the list beside it, and one open letter with a note an agent left on it. The blue sheet for the answer lies under the letter, and the next two look out at its side">
</picture>

All your mailboxes come together in one inbox, and a letter you keep is in one of three places: Inbox, Later or Done. Deal with it and it is out of sight.

Agents work on the same mail through the `lihua` command. Claude Code, Codex or anything else that runs commands or speaks MCP can read and sort it, and write and send letters for you. You decide how far they may go, and what they move can be put back (spam and deleted mail until you or your mail service clears it). Every letter they send counts down for a minute on your screen first, for you to read it or to stop it.

The name: for decades every Chinese student has written letters for a boy called Li Hua, because the English exam always begins "Suppose you are Li Hua". Now Lihua writes the letters for you. It is also how you say 狸花, the tabby cat.

## What it does

- **People first.** Letters from people are on top. Updates and newsletters stand below them, a few of each, and one press clears all of a kind. Sign-in codes are there to copy. Make somebody a priority sender, be it your boss or your child's school, and what they write comes before all other mail.
- **One after the other.** One letter is always open, with the sheet for your answer right under it. When you are done with it, the next one lies there. Double-click a letter in the list to give it a window of its own.
- **You see who it is from.** Companies come with their logo, and people with a stamp of their own. It shows their picture where there is one, or the one you give them, and so does your own. Press on anybody a letter names for their address, all mail with them, or to block them or their whole domain.
- **New senders wait.** People and newsletters that write to you for the first time stand by themselves until you let them in, or don't. Receipts, tickets and codes come straight through. Switch this off if you would rather have everything at once.
- **Invitations** say when, where and who else comes. Accept, Maybe or Decline is one press, and the organizer's calendar hears of it. All letters about one meeting are one conversation.
- **Later** brings a letter back on the day you choose, or sooner if someone writes. A letter you send can come back too, if nobody has answered it by then.
- **Notifications** are set for each mailbox: every email, people and codes, only people you know, only priority senders, or nothing. Each has the face of whoever wrote, and buttons for what you are likely to do: copy the code, accept the invitation, reply, or have Claude or another agent reply. While you are in Lihua, its own window tells you.
- **Pins and folders** are those of your mail service. What has a star in Gmail is pinned here, and the other way round. Make, rename or delete a folder here, and it is so there.
- **Letters that read well.** What people write is set in the same type at a comfortable width, and newsletters, tickets and receipts look the way their sender made them. Any letter can be seen the other way too. No scripts run. Pictures from the internet show by themselves unless you switch that off. In spam, in deleted mail and in what still waits to be let in, they show only when you ask. A press on a picture opens it in the same window, and on a Mac Space looks into any attachment. One press saves all files of a letter. Those of a whole conversation are in one list, and so are those that went between you and somebody, each with the way to its letter. Print a letter or its whole conversation, or save either as a PDF.
- **Writing** with formatting, attachments and pictures in the text, now or on Friday at three, and a few seconds to take a sent letter back. Move the edge between a letter and your answer for more room, or give what you write a window of its own. An answer leaves from the address its letter came to, and a new letter from the first of your mailboxes, whose order is up to you. If you reply to all on a letter that came to you as a blind copy, Lihua says what that gives away. Have as many signatures as you like, with formatting and pictures or in HTML of your own, and pick another one while you write. Drafts are those of your mail service, so a letter you began on your phone can be finished here, and the other way round.
- **Search** through everything as you type. A few letters of a name offer you that person, words such as “pdf” or “March” can be taken as they are meant, and the operators are those of Gmail: `from:lin has:pdf on:2026-03`. What you most likely look for comes first, and then the newest. The mail you already have comes in the background, the newest first. Once more ⌘F, and you look through the open letter alone.
- **Keys** for what you do often, single letters too once you switch them on, and ⌘K for the rest. All of these can be changed. On a touchpad, two fingers push a letter in the list aside: to the right and it's done, to the left and it's pinned. Push it further to mark it read or unread, or to delete it. Take it back before you let go, and nothing happens. Each of the four can do something else if you like, such as Later. On Windows there is only the short push so far.
- English and Chinese, light and dark, and a desk in six colours.

## Status

It is young. It runs on macOS, Windows and Linux, but only on macOS has anybody lived with it so far. On the other two all tests pass, its windows look the way they should, and freshly installed copies have signed in to a test mailbox, sent mail and opened attachments. It signs in with IMAP and SMTP, which covers Gmail, iCloud, Fastmail, Yahoo, QQ Mail, 163, Feishu Mail and most others, with a password that the service makes for it alone. With Outlook.com, Hotmail and Microsoft 365 you sign in on Microsoft's own page instead, so Lihua never sees your password. Sync and sending are tested against real server software and against stand-ins for Gmail, QQ Mail and Microsoft. Of the services themselves only Gmail, iCloud and Outlook.com have been tried so far, and no company's mailbox at Microsoft 365. Of the calendars that get your answers to invitations it is only Google's. So keep your other client around.

What is missing:

- mailboxes that several people share at Microsoft 365, and the Microsoft 365 that 21Vianet runs in China
- a download; for now you build it yourself
- a phone app to install. Lihua runs on iPhone, iPad and Android already, but so far only in simulators. While it is closed, it hears of new mail at once if you have a server. Otherwise the phone lets it look only now and then
- older spam and deleted mail. The newest 500 of each come along, and whatever is caught or deleted from then on. For those before, go to your mail service's website
- colours, fonts and pictures from the web in what you write. A draft from another mail app that has any loses them once you change it here
- on Linux, the countdown of what agents send over all your windows. Wayland lets no app lie over the others, so it is in Lihua, and in a notification while you are elsewhere
- on Linux, a button on the notification that copies a code. GNOME lets an app copy only after a press in its own window, so a press on the notification opens the letter, and the button is there
- the way back from a server. To keep your mail on one computer only again, you unlink that and add your accounts anew

## Try it

You need [Rust](https://rustup.rs) and the nightly [nsh](https://nsh.dev) (install it, then run `nsh upgrade --nightly`), and one of these systems:

- macOS 14 or later
- Windows 10 or later, with the Visual Studio Build Tools and Git Bash
- Linux with GTK 4.14 or later, such as Ubuntu 24.04, with `clang`, `libgtk-4-dev` and `libwebkitgtk-6.0-dev`

```sh
git clone https://github.com/songkeys/lihua
cd lihua
scripts/package.sh --run
```

This builds Lihua into `.nsh/out` and opens it. The first build takes a while, half an hour on a slow computer. The letter that greets you lets you look around first, with sample mail and without an account.

## Working with an agent

One press on Settings › AI assistants installs the `lihua` command, and shows Claude Code, Codex and others that read skills how to use it. For agents that connect over MCP the command is `lihua mcp`:

```sh
claude mcp add lihua -- ~/.local/bin/lihua mcp    # on Windows: lihua mcp
```

After that, ask your agent what needs you today, or to tell Tom that Thursday works. What it sends counts down in the corner of your screen, whatever you are doing: press it to read the letter, or stop it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/sending-dark.webp">
  <img src="docs/images/sending-light.webp" alt="The corner of a screen with a letter that Claude Code is about to send: to whom, why, and what it says. Under it are the seconds that are left, Send Now and Stop">
</picture>

If you want to go over a letter first, ask for a draft. That waits in the app: send it, change it, or send it back with a word on what to change.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/answer-dark.webp">
  <img src="docs/images/answer-light.webp" alt="A letter on white paper, and under it on blue paper the answer Claude Code drafted, with what to do about it: send, edit, or have it rewritten">
</picture>

The robot at the left of the window has a page about every agent: what it read, what it did, and why.

The robot over an email hands that one to an agent. It opens Claude, ChatGPT, T3 Code, Grok Bot, Grok Build, GitHub Copilot, Antigravity, Conductor, Zed or Claude Code with a line that says how to read the email, and you write the rest. Orca, Hermes, OpenClaw and OpenCode take nothing from other apps, so you paste that line there. Every conversation also has a link, under Copy Link, and agents give it along with what they tell you.

| Level | What agents may do |
| --- | --- |
| Only read | read and search |
| Read and sort | also file and delete mail, block senders and leave mailing lists |
| Read, sort and send | also write and send letters, each of which counts down for a minute before it leaves |

Read, sort and send is where it starts. Each account can have a lower level of its own, and one switch turns all agents off.

These levels keep an honest agent within what you allowed. A letter from somebody else may still talk one into sending something, and while you are away from your screen, nobody stops that. Where you cannot have it, choose a lower level. They are not a sandbox: a program that runs as you could read the mail on your disk directly.

## The command alone

`lihua` needs neither the app nor a desktop. So it also works on a Linux server, for you and for the agents that live there:

```sh
cargo install --locked --git https://github.com/songkeys/lihua lihua-cli
lihua sign-in you@gmail.com    # at lihua.app, or at your own server with --server
lihua list
lihua skill install            # shows the agents on that machine how to use it
```

`lihua devices add` makes a link that lets another device in, and `lihua agents token hermes --level read` a token with which an agent works at the server from anywhere. Only you can do that, at a terminal of your own. `lihua --help` has the rest.

## With a server

Before you add your first mailbox, Lihua asks where your mail is to be kept. It suggests our server, lihua.app: that gets and sends your mail with your computer off, keeps all your devices the same, and lets agents work there directly. On one device alone, Lihua does so only while it is open. You can close its window: it stays in the Dock on macOS, and in the tray on Windows and Linux. Or run a server of your own, which can do all that lihua.app does and comes with the `lihua` command:

```sh
cargo install --path crates/lihua-cli
lihua server run    # at 127.0.0.1:8420; the first time it prints an invitation
```

Or it runs in a container, and `docker logs lihua` shows the invitation:

```sh
docker build -t lihua .
docker run -d --name lihua --restart unless-stopped -p 127.0.0.1:8420:8420 -v lihua:/data lihua
```

It speaks plain HTTP, so put something in front of it that speaks HTTPS, such as Caddy or `tailscale serve`. Then add your first mailbox in the app, where you choose "Your own server" and type its address. If your mail is in Lihua already, "Move to a Server…" under Settings › Devices takes all of it there. On your next device you sign in with the mailbox you added first or another that you have allowed to, or with a code from the same page, which a phone reads with its camera.

Whoever is new on your server needs an invitation, which `lihua server invite` makes. Start it with `--open`, and it takes in everybody who has a mailbox, as lihua.app does. `--room 100` lets the first hundred people in that way.

The server keeps what letters say, and their files, for 30 days; `--keep` changes that. Of older ones it knows who wrote, when, about what and how they begin. Your devices have all the words, and get the files when you open them. When an agent searches at the server, your mail service looks through the older ones. Gmail and Outlook.com do that well. QQ Mail, Exmail and NetEase cannot, by what others report, and the agent is told so.

To back your server up, stop it and copy what it keeps: the volume of the container, or the folder that `lihua server run --help` names. The key to everyone's passwords is in there too, so keep the copy safe, or have the key elsewhere with `--key-file`. When you put a copy back, your devices notice and go on from there, and mail that came since is fetched again. Only a letter that was to leave later, and has left since, leaves a second time.

This part is new. Its tests pass on Linux too, and lihua.app has looked after three mailboxes in daily use since the end of December 2026, all of one person.

## Your mail stays yours

Every device has your mail in a SQLite database of its own. If you keep it on that device alone, it goes straight between there and your mail server, and nothing goes through a server of ours. Your passwords, and what Microsoft hands out in place of one, are in the system keychain. If you choose a server, lihua.app or your own, that has them instead, encrypted, with the letters of the last 30 days and the beginnings of older ones, and whoever runs it can read your mail. When there is something to tell, it calls your phone, an iPhone by way of Apple and any other by way of Google. The call does not say what came. For that the phone asks your server. Apple takes calls only from us, so if the server is your own, those to an iPhone pass through lihua.app. Under Settings › Devices you can have it delete everything. There is no sign-up and no telemetry.

Three things are asked for elsewhere. When somebody writes from a company, Lihua gets its logo from the company's own website. A person's picture comes from Gravatar, where many people keep one for all to see, or from QQ Mail if they write from a QQ number. Gravatar is asked with a hash of the address and can tell from that whom you write with, so it has a switch of its own. And a letter gets its pictures and web fonts from where the sender keeps them, so the sender can tell when you opened it. One switch in the settings turns off all three.

## Working on it

```sh
nsh run                                                  # the app, reloading as you edit
cargo fmt && npx prettier@3.10.3 --write "**/*.{ts,tsx}" # lays the code out the way CI wants it
cargo test --workspace                                   # the store, mail formats, sync and the command
scripts/test.sh                                          # the app together with its engine
scripts/test.sh macos                                    # what only a real window shows (or linux, or windows)
```

The app that `nsh run` opens has one page more in its settings, Devtools. There you can have your first day with Lihua again while your own mail stays as it is, choose what the servers answer then, and see every kind of notification. A package has that page too when it finds `LIHUA_DEV` in its environment.

The tests against a real mail server do nothing until you name one; `crates/lihua-sync/tests/servers.rs` says how.

- `crates/lihua-core`: the local store, reading and writing mail, search, and the rules agents work under
- `crates/lihua-sync`: IMAP, SMTP, Microsoft Graph and the keychain, and following a server
- `crates/lihua-server`: the server, which looks after many people's mail while their devices are off
- `crates/lihua-cli`: the `lihua` command, and the MCP server
- `crates/lihua-notices`: notifications on a Mac and an iPhone, and what an iPhone runs for them while the app is closed
- `ext/lihua-native`: the engine as a module the app calls
- `App.tsx`, `src`, `components`, `windows`, `ui`: the app

[Architecture](docs/ARCHITECTURE.md) says how the parts work together, and [Design](docs/DESIGN.md) why it looks the way it does.

## License

Lihua is under the [Apache License 2.0](LICENSE). The icons in `assets/icons` come from [Lucide](https://lucide.dev) and keep [its license](assets/icons/LICENSE). The hash in `components/light.ts` is by Mark Jarzynski and Marc Olano, under the [MIT License](components/light.LICENSE). The table of traditional and simplified characters in `crates/lihua-core/src/store/simplified.txt` is from [OpenCC](https://github.com/BYVoid/OpenCC), under the Apache License 2.0 as well.
