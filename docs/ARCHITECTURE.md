# Architecture

One SQLite database on the user's machine holds the mail. The app, the `lihua` command and the MCP server all open it through `lihua-core`, so they see the same mail, obey the same rules and write the same log. When one of them changes something, the others notice within a moment and show it.

```
  app (TypeScript, Native Shell)      lihua (command line, MCP)
        │ ext/lihua-native                  │
        ├──────────── lihua-core ───────────┤   store, search, messages, rules
        └──────────── lihua-sync ───────────┤   IMAP, SMTP, passwords
                      lihua-server ─────────┘   many people, HTTP
```

## The store

**Conversations.** Messages are tied together by the ids in `Message-ID`, `In-Reply-To` and `References`, never by subject. A letter's id is derived from the letter itself, so rebuilding the database gives the same one. A conversation goes by whichever letter of it came here first, so its id may change then.

**Three places.** A conversation is in Inbox, Later or Done. Done archives it on the mail server, Later is Lihua's own and leaves that alone, and a new message brings either back to Inbox unless the conversation is muted. Mail from someone new waits in the screener, except codes and notices, which follow something the user just did.

**Done never hides unread mail.** Whoever puts a conversation away says how many of its messages they saw (`thr_8k2m.4`). If more have come since, that is refused. Without the number nothing is checked.

**Pins and folders are those of the mail service.** What is pinned has the flag that Gmail shows as a star, so other mail apps show it too, and what has a star there is pinned here. Mail services flag letters and know of no conversations: pinning one flags its last letter, and it is pinned for as long as any letter in it has the flag. The folders are the user's own there, under the names they have there. One that is made, renamed or deleted here is so at once, and then the service is told; if it refuses, that is taken back here and the user hears why, on each of their devices. Deleting a folder deletes no letter: what is in it goes to the archive first. Putting a conversation into one takes it out of the inbox. Where folders are labels, as at Gmail, it may be in several. Elsewhere a letter is in one place at a time, so whoever moves it on takes it out of its folder.

**An account has addresses.** One to sign in with, and others its mail comes to. The first sync finds those in the mail the user has sent, and the settings can change them. An answer goes out from the address its letter came to, and nobody, agents included, can write from an address that is not on the list.

**What the mail server still has to hear.** The store compares where each message should be and which flags it should have with what the server had last, and keeps the difference in `wants`. Changing something twice leaves one row, and undoing it in time leaves none. What the user did here wins over what the server says until the server has heard of it.

**Commands.** Whatever the app, the command line or an agent wants changed is a command (`store::Command`) with an id of its own, and one function carries it out. If it cannot be done, nothing of it stays; of several conversations each is done or refused by itself. The ids of what it makes come from the command's own, so the same command on the same mail gives the same result anywhere.

**A draft has versions.** Every change gives it a new one, and whoever changes, sends or discards a draft names the version they had before them. If that is no longer the latest, they are refused and can look again. What the user writes is never lost that way: it becomes a draft of its own.

**Files go by id.** What is attached to a draft is copied into the store first, so what was attached is what is sent.

**Search is meant for years of mail.** [FTS5](https://www.sqlite.org/fts5.html) keeps an index of what one sees of a letter: its subject, who is on it, its words and the names of its files. Where its links lead is left out. In a real mailbox of 56,000 letters that was three quarters of all text, and it brought up letters in which nobody could see why. The first two letters of every word are indexed as well, because the search runs while the user is still typing.

Nothing marks where a word ends in Chinese, Japanese and Korean, so each of their characters is indexed by itself, and a word is found as characters that stand side by side. If several words were typed as one, such as 新加坡机票, they only have to stand near each other, wherever one would part them. Traditional characters are taken for simplified ones on both sides, by the table of [OpenCC](https://github.com/BYVoid/OpenCC), so either finds the other.

What was found is listed by date, since most look for something recent. If it is more than one sees at a glance, up to three letters stand above the others: those that have the words in their subject or in a name, and of these the ones from people and the newer ones. [Yahoo tried that on its users](https://doi.org/10.1145/3038912.3052659), who got to their letter sooner than with a list by date alone. Where nothing is found, the words may stand anywhere in a letter. If even that does not help, a word that is in no letter gives way to the one that is spelt most like it, and the app says so. An agent is not told, for it would learn words from mail that is closed to it.

A rare word is looked up first and then its conversations. With a common one it is faster to go through the conversations from the newest until there are enough, so that is what happens from 2,000 matches on. In that mailbox half of all searches take less than 10 ms on an M1 Pro, and the widest, such as “in”, 60 ms.

**The log.** What the user or an agent does to a conversation or a sender is written down: who did it, why, and how things were before and after. Undo puts back each part that nobody has changed since. What agents write and what is sent is in the log too, but Undo does not reach it, and settings are not in it. What an agent only reads is written down for the user as well: the places it lists, what it searches for, and every conversation and file it opens. The same again within the hour is no news, and after 30 days all of this is forgotten.

## In step with the mail server

One process looks after a store at a time: the app while it runs, otherwise the `lihua` command for as long as it takes. A lock on `sync.lock` says who.

Each account has one IMAP connection, which goes round in a loop. It tells the server what is in `wants` (flags first, since what has moved goes by another number), looks at the mailboxes that are due, downloads what is new with the newest first, goes on with old mail, and then waits for the server to speak up (IDLE) or for something to change here. Of a message over 1 MB only the beginning comes; the rest is fetched over a second connection when somebody opens it.

**Nobody waits for years of mail.** Lihua reads the inbox, the archive, sent mail, Spam and Trash, and the user's own folders. The first look takes the headers of the newest 500 messages in each, and with those the app can be used. The rest comes in the background, always the newest first: what the letters of the last month say, then the headers of all others, and then what those say. Headers before words is what [RFC 4549](https://www.rfc-editor.org/rfc/rfc4549.txt) advises. The store knows how far it has got, so a connection that breaks costs little, and a search can tell how far back it reaches.

Of an old letter no more than the first 128 KB are read, and its files come when somebody opens them. Old mail may bring in 1,000 MB a day, and twice that on the first, because [Gmail closes for the day at 2,500](https://support.google.com/a/answer/1071518). It is no news either: nobody is told of it, and whoever wrote it is no stranger.

**What was thrown away stays by itself.** Of Spam and Trash the newest 500 come at first, and from then on whatever is caught or deleted, here or on another device. What is older there is about to go, so it stays with the mail service, and the end of the list says how many there are. Nobody is told of such a letter, its sender is as unknown as before, and nothing that comes later joins it, for spam may name whatever conversation it likes. Taken out of there, or answered, it is a letter like any other. When the service has cleared one it goes here too, but not while somebody is answering it.

**Drafts lie at the mail service too,** in its folder for them, so a letter begun on a phone can be finished here and the other way round. A message there cannot be changed. So each version goes up as a message of its own, and then the one before it goes. That is ten seconds after the last change, later with large files, and at once when Lihua is closed. `copies` says which message is which version of what draft. All else in that folder comes from other programs and is taken in: the letter that a draft answers is found by its references, and the quote and the signature come off, since every letter gets those as it leaves. An agent's draft that waits for the user is there as well, but nothing that is on its way or leaves later, or it might be sent from there a second time.

What is gone from there goes here too, unless the service may only be hiding it: QQ Mail leaves things out of its lists for a while, and NetEase what is older than a month. A draft that was changed in both places becomes two. One that is only looked at stays as it is. Here a draft is Markdown, so one with colours, fonts or pictures from the web loses them once it is changed here.

**A look at a mailbox is mostly one short question.** Where the server numbers its changes (CONDSTORE), Lihua asks for those alone, and the number of messages shows whether any have gone. If that does not add up, it compares the newest 1,000 with what it knows, and only then all of them. Where the server does not, the newest 1,000 are compared every time, and all of them once a day.

Some people have a hundred folders, of which hardly any changes in a day. Where the server can ([RFC 5819](https://www.rfc-editor.org/rfc/rfc5819.txt)), it says in one answer how each of them is now, and only those that are not as before are opened.

Servers differ from the standards and from each other. Lihua asks for little, so that little can go wrong, and what it has to know about Gmail's labels, QQ Mail's late counting or NetEase's demand that an app says who it is stands next to the code that deals with it. A server that lists a message and then will not hand it over does not keep the others from coming.

Signing in takes an address and a password. The server is known by the address, or by who receives the domain's mail. Anyone on the way can forge that second answer, so it only chooses among the services listed in `providers.rs`; any other server has to answer under the domain's own name with a certificate the system trusts, or the user types in where it is. Passwords are only ever sent over an encrypted connection, unless the server is this machine. On the user's computer they are in the system's keychain. A Lihua server has none, so there they are in the store, sealed with a key from a file that can be kept somewhere else, and each opens only for the servers it was given for.

## One store, several devices

A store can be a server's, and other stores can follow it. Then only the server deals with the mailboxes, and each device has a copy of everything but the files, which come when somebody opens them.

**The first account decides which it is.** Its mail stays on this computer, unless the user chooses a server on the sheet they sign in with, before that account is added. That is how RSS readers do it, where [an account can be "On My Mac" or with a service](https://netnewswire.com/help/mac/5.1/en/syncing-accounts.html), and [Bitwarden](https://bitwarden.com/help/change-client-environment/) with its self-hosted servers. On the next device the user says that they have used Lihua before and signs in, or gets in with a code, or with a link that has the address and the code in it. When a computer stops following its server, its copy is deleted once the server has heard of everything that was done there, or when the user says to go without that.

**A computer can move to a server later,** from Settings › Devices. Signing in anew over there would read all the mail once more and lose what only Lihua knows: what waits for later, the drafts, who was let in, and the log. So the computer signs its accounts in at the server and hands over its tables row by row (`moving.rs`). A database file would be simpler, but a server should not open one that somebody sends it. What letters say stays out of it, since the server fetches as much of that as it keeps. From then on the computer is a device of that server, and still has all it had. It comes in with its first mailbox, and where somebody has that one already without signing in with it, only the user can say whether that is them on another device. Either all of this works or nothing has happened: the computer's store changes in one transaction at the very end, and the server deletes whoever did not get that far, who can then try again with the same invitation. Whoever signs in on another device meanwhile is told that nothing is there yet, and only by beginning anew do they cut the move short. The server begins to look after the mailboxes when the computer asks it for the first time what is new, so no two engines ever do that at once. Both have to run the same version of Lihua, because the rows are those of its tables.

**The server numbers what changes.** Every row that devices have too (`mirror.rs` lists them) has one entry in `changes`, with the number of its last change. Triggers write it, so no code can forget to. A device asks for what came after the number it knows and gets those rows as they are now. The first time it gets everything, in the order the app has use for it: the settings, what waits in the inbox, then the rest. Entries are never removed, so a device may stay away for as long as it likes. It starts over only when the server was put back from a backup.

**A device runs the same commands.** What the user does there is done to the copy at once, by the code the server will run, and waits in a queue. Whenever the server tells something new, the device takes its own changes back, puts in the server's, and does again what is still in the queue. An order leaves the queue once the server's changes show it. The server has the last word, and what it refuses is taken back. An order has an id and is carried out once, however often it is handed over. With what the user did, the device says which time zone they are in, so "tomorrow at nine" is their nine o'clock for an agent at the server too.

**Three tasks keep a device in step,** and none waits for the others. One hears what is new, one hands over what was done here, and one fetches what letters say, the newest first. When the connection breaks they try again after a second, and then after longer and longer pauses, up to half a minute. The pauses are a little random, [so that devices do not all come back at once](https://websocket.org/guides/reconnection/) to a server that was away; [backon](https://docs.rs/backon) works them out. When the computer has slept or the user asks for new mail, everything starts anew with a new connection, because a dead one can go unnoticed for minutes. What keeps a device from its server is noted in the store with the time the server was last heard, so whoever shows the mail can say how old it is.

**The command works on a linked computer** whether the app is open or not. It catches up with the server first, in ten seconds at most. What the user does is handed over before the command ends, or later if the server is out of reach. What an agent wants changed is left to the server, which knows what the agent may do, so without the server agents can only read.

This is the model [Replicache describes](https://doc.replicache.dev/concepts/how-it-works), and the taking back is what SQLite's documentation [proposes for undo](https://www.sqlite.org/undoredo.html). The engines there are to do it for us did not fit in December 2026: PowerSync, Electric and Zero need a database server behind them, Turso Sync is in beta and lets the last push win, and Syncular's server is written in TypeScript. Lihua's has to be a file and a program that anyone can run at home, and the same engine has to work on a computer without any server.

## A server for many people

`lihua server run` looks after people's mail while their devices are off. It is one program and one folder.

**Everybody has a home of their own:** a folder with a store and an engine, the same as on a single computer. Nothing that one person asks for can reach the mail of another, nobody waits for what another one writes, and when somebody leaves, a folder is deleted. All they share is `server.db`, which knows who lives there and what lets them in.

**Whoever has the password of a mailbox is let in.** There is nothing else to sign up for. The first mailbox somebody brings is what they sign in with from then on, and it shows them all the others. Those let nobody in until the user allows it in the settings, one by one, because whoever else has the password of such a mailbox would see everything there is. Whoever comes with one that lets nobody in is told so, and does not find themselves somewhere empty without a word. They can still begin anew with it, and then it signs them in and nobody else can allow it any more. `server.db` settles that for everybody, one at a time, and a person's own store takes over what comes of it. Which one comes after another is for the user to say, so the only one that signs them in cannot go before they have allowed the next, nor can one take its place that signs somebody else in. Somebody new needs an invitation (`lihua server invite`), unless the server is open to all, as the one at lihua.app is. A device that is in already can show a code for the next one.

**A device has a token** of 200 random bits, of which the server keeps only a hash, and which can be taken away again. The token of a device opens `/v1` and that of an agent `/mcp`, and it says which it is in its first letters, [as GitHub's do](https://github.blog/engineering/behind-githubs-new-authentication-token-formats/), so that one that has leaked can be recognised. A computer whose token was taken away keeps its copy, and what is done on it waits. The server says whose mail a new token leads to, and the computer takes only one for the same person's, so that what waits there never gets to anybody else.

**They speak JSON over HTTP** (`protocol.rs`). The server answers `GET /v1/changes` once there is something to tell, or after 25 seconds. That is [long polling](https://www.rfc-editor.org/info/rfc6202/): it gets through every proxy, and there is no open stream whose end nobody notices. The text of letters and their files are sent when a device asks for them. A file that goes out with a letter goes up in parts of a megabyte. [Traefik](https://doc.traefik.io/traefik/reference/install-configuration/entrypoints/) cuts off what takes longer than a minute and [nginx](https://nginx.org/en/docs/http/ngx_http_core_module.html#client_max_body_size) takes no more at once, and after a break the next part begins where the last one ended. What a device asks for is done to the end, even if the connection breaks meanwhile.

**What letters say stays on a server for 30 days,** or for as long as `--keep` says. Of older ones it has what lists need: who wrote, when and about what, how the letter begins, and the names of its files. The devices have all the words, and the mail service has everything. So when a device comes that has no copy yet, or somebody opens an old file, the server fetches that and forgets it again within the hour. An agent there reads old letters the same way. Others draw the line elsewhere: [Nylas](https://developer.nylas.com/docs/provider-guides/imap/) keeps 90 days, and [EmailEngine](https://learn.emailengine.app/docs/support/security-faq) keeps no copy of the mailbox.

What is forgotten is gone from the disk too. SQLite [leaves deleted words in the search index](https://www.sqlite.org/fts5.html#the_secure_delete_configuration_option) until that part of it is written anew. So the server does that with all of it afterwards, and empties the log that SQLite writes ahead.

**Agents need no device either.** Behind `/mcp` are the tools of `lihua mcp`, for the mail of the person whose agent it is.

**The mail service searches what old letters say.** When an agent looks for words at the server, that signs in to the mail service and asks for each of them which letters have it. Who wrote a letter, when, about what and with which files it knows by itself, so it puts the answers together and what comes out is one list. Mail services know whole words, the way somebody has written them, so Chinese is looked for in simplified and in traditional characters. In a real mailbox with 54,500 old letters Gmail found 98 % of those that have the words in full. It is asked in the language of its own search box, others with the search of IMAP. Those look at the text alone. Gmail looks at the addresses too, so the user's own name finds also letters that are only addressed to it.

Some services do not look at the words, and do not say so. By what others report Tencent's [names every letter](https://github.com/emersion/go-imap/issues/206) and NetEase's [none](https://github.com/emersion/go-imap/issues/404), so they are not asked. Any other that names every letter is found out by a word that stands nowhere. In both cases old letters are found by sender and subject alone, and the agent is told so. A service that finds nothing cannot be told from one that has nothing, and [Alibaba's](https://github.com/mscdex/node-imap/issues/686) may be such a one.

An agent on a computer that has the mail need not go to the server. All of it is searched there in a few milliseconds, so both the skill and the server tell it to do that.

**People say what the server connects to,** so it could be used against others. It connects only to public addresses unless it was started with `--any-address`, and tries passwords for the same mailbox only so often.

It speaks plain HTTP, and something in front of it has to do the encryption: devices send nothing over an open line, except to a server on the same machine. What every server needs comes from axum, tower-http, governor and rmcp. Whoever runs one can read the mail on it, sealed passwords or not, because it has to get into the mailboxes by itself.

## Mail as text

Mail is hostile input. `body::Document` rebuilds a message from the structure it recognises (paragraphs, lists, quotes, links) and drops everything else, including text that is marked as hidden. Agents get that document, and the user reads the same one.

Mail that was designed is shown to the user as its sender drew it, by `body::original`, in a web view that runs no scripts. It loads pictures and web fonts from the internet unless the user has switched that off, and in spam, in what was deleted and in what waits in the screener only when they ask. The page that comes next is got ready without them, or its sender would take the letter for opened. Addresses that name the user's own machine or network are taken out. Everything else goes: the page is cleaned by a list of what may stay, and a content security policy stands behind that. Such a page can still hide words from the user that an agent reads, with its style sheet or simply in white on white. Whoever wants to be sure has the menu show the words alone. The interface itself has no permission to use the network at all. A page that is made to keep the machine busy is given up before it does, and shown by its words.

**Nobody waits for a page.** A new web view shows nothing for half a second, so four of them stay awake and are used again ([`components/pile.ts`](../components/pile.ts)): for the open letter, for the next, for the one the pointer rests on, and for the last one, since people go back. Style sheets that a page imports from elsewhere would hold it back until all of them are there. They are taken out, and fonts come once the words can be read. The web views keep cookies and a cache in memory only, each for all the letters that lie on it one after the other.

**Pictures are files.** Those that came with a letter are here. One that its page has from the web is fetched once more when the user presses on it to look at it, copy it or save it, and not before. That tells its sender nothing new, since the page had it from there. The engine does it, by the rules for logos below, and keeps the file in `pictures` for a day.

## Invitations

A letter that asks somebody to a meeting, moves it or calls it off has a calendar file in it ([RFC 6047](https://www.rfc-editor.org/rfc/rfc6047.txt)). [calcard](https://docs.rs/calcard) reads that, and what it says is kept with the letter. The file alone makes it an invitation, whoever sent it, so nothing has to be guessed. One that asks nothing, such as that of a ticket, stays a file to open.

**All about one meeting is one conversation.** These letters do not name those before them, as answers do. The meeting has an id of its own, and that is noted among the Message-IDs. The last letter says how things are now. The next hundred dates of a series are worked out when a letter comes. A meeting of every workday has used those up in five months, so the rule by which it repeats is kept as well, for the dates after them.

**An answer is a draft** that says yes, maybe or no as well. So there is time to take it back, an agent may send it only if it may send, and any device can write it. It goes to the organizer that the file names, who may be somebody else than the sender, and from the address that was asked, since the organizer's calendar knows nobody else. The last part of the letter is a calendar file with the answer, which is where calendars look for it. It lies in Sent like any other letter. In the conversation it is no letter more, and the invitation stays where it is. What the user has said to a meeting is their last answer to the time that it has now, from when it is on its way, or else what stands in the list that the organizer keeps. When others answer to a meeting of the user's own, that is an update, and the list says who comes.

Google Calendar writes its letters by a form. For those Lihua shows what is in the file, and the letter only when asked. In others the organizer's own words are to be read, so the letter is shown too. There is no calendar in Lihua: the file opens in the one that the computer has.

## Faces and logos

A company is asked itself for its logo: at its domain, where [BIMI](https://bimigroup.org/implementation-guide/) has a place for it, and then on its site, which says what a phone should show on its home screen. A person's picture comes from the service their address is with, which so far means QQ Mail, or from [Gravatar](https://docs.gravatar.com/), where people put one for all to see. That one gets a hash of the address and so learns whom the user writes with, which is why it has a switch of its own. Where there is no picture of a person, the logo of the company they write from takes its place. What the user chose themselves is never replaced. Their own picture is looked for in the same way, at all of their addresses.

It takes the user's leave to load pictures from the internet. Then a company is asked once mail from it got into the inbox, where its notices go without being let in, or once the user wrote to it. People are looked up once the user let them in or wrote to them. Whoever wrote before Lihua came counts as let in, and while the screener is off everybody does. Spam and whoever waits in the screener are not looked up, and what lies in Spam shows no picture at all, since it may come in the name of somebody the user knows. Nor is a domain looked up under one where anybody can have a name, such as `workers.dev`: a name for one letter alone would tell its sender that somebody has got it. What a letter names must not lead to the machines beside this one, so the lookup takes only HTTPS, follows five redirects at most, and drops every address that is not public when it asks for a host's. Four are looked for at once, whoever is on the screen first.

What came of it is a file in `faces`, empty where there was no picture, and counts for a month. When nobody answered, nothing is kept.

## Agents

An agent is a name with a level: read, triage, draft or send. Each account can set a lower limit of its own, and one switch turns all agents off. An agent's draft waits for the user's approval, unless the agent may send by itself and the user has written to every recipient from the same account before. The approval is for the version the user was looking at: if the agent rewrites the letter in the meantime, it stays where it is.

These rules keep an honest agent within what the user allowed, and a misled one from doing lasting harm through Lihua. They do not contain a hostile program running as the same user, which could read the database directly.

## Sending

A draft goes from editing to queued, waits out the time the user has to take it back, and is then sent once. When the user quits, their letter leaves first, then the app does, and a system that shuts down waits for both; a Lihua server only has to hear of it. What an agent sends by itself waits its whole minute, if need be until Lihua runs again. The moment the server has taken it, that is written down, and only then is the letter filed. It is a draft until it is in its conversation, so it is never out of sight in between. If the connection breaks while the server is taking it, nobody can know whether it went out, so it stops at "unsure" and the user decides. Neither Lihua nor an agent sends such a letter again.

## New versions

A new version is a release on GitHub with a manifest beside it, `latest.json`. The app asks for that soon after it starts and every four hours, unless the user wants to look for themselves. What is newer is loaded, checked and unpacked at once, and takes the place of the app when the user quits. The [updater of Native Shell](https://nsh.dev/docs/app-updates) does the work, and `src/updates.ts` says when.

**The manifest is signed** with a key of our own, and the app takes nothing that is not. On a Mac the updater only looks whether a new app is signed, not by whom. So whoever got into the account at GitHub could otherwise put a program of theirs in the place of everybody's mail app.

**GitHub builds it, and a computer of ours signs it.** Each commit on main is built for the Mac, Windows and Linux on GitHub's machines, from the source alone and without any key (`.github/workflows/package.yml`). `scripts/release.sh draft` takes what came out of the newest one, signs the app for the Mac, has Apple notarize it, signs the manifest for all systems, and leaves everything at GitHub as a draft, to be tried first. `scripts/release.sh publish` lets everybody have it. The keys are only on the computer where that runs, since at GitHub they would be in the hands of whoever got in there.

**What is installed has mail in it.** The store of 0.1.0 has schema 18. Whoever changes that writes the step from the one before as well, or the next version stands before a store that it cannot open.
