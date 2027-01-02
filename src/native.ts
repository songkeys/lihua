// The engine's side of the conversation: its types as they come over the
// bridge, and one typed function per call. `ext/lihua-native` answers them.
import { Apps, Mail } from "lihua-native";
import { explain } from "./text";

export type Place = "inbox" | "later" | "done" | "screener" | "spam" | "trash";
/** A folder is one of the user's own, by its name. */
export type View = Place | "pinned" | "sent" | { folder: string };
/** `returned` is a letter of the user's that could not be delivered, `invitation` one that asks them to a meeting. */
export type Kind = "person" | "invitation" | "code" | "notice" | "newsletter" | "returned";
/** What of the inbox is cleared at once: one part of it, or what nothing was added to for two weeks. */
export type Sweep = "invitations" | "notices" | "newsletters" | "old";
export type Level = "off" | "read" | "triage" | "send";
/** What of the mail that comes to an account the user is told of at once. Each has less than the one before it. */
export type Notify = "everything" | "people" | "known" | "priority" | "nothing";
export type DraftState = "editing" | "waiting" | "queued" | "sending" | "sent" | "failed" | "unsure" | "declined";
export type Verb =
  | "done"
  | "inbox"
  | "later"
  | "spam"
  | "trash"
  | "read"
  | "unread"
  | "pin"
  | "unpin"
  | "file"
  | "unfile"
  | "mute"
  | "unmute"
  | "note"
  | "draft"
  | "send"
  | "decline"
  | "welcome"
  | "block"
  | "prioritize"
  | "deprioritize"
  | "unsubscribe"
  | "sort"
  | Reading;
/** What an agent only read: the letters in a place, what a search found, a conversation, a file. */
export type Reading = "list" | "search" | "open" | "fetch";

export type Person = { name: string; address: string };
export type Endpoint = { host: string; port: number; security: "tls" | "starttls" | "plain" };
export type Hosts = { username: string; imap: Endpoint; smtp: Endpoint; keepsSent: boolean };
/** Where a mailbox is: on servers that take a password, or at Microsoft, where the user signs in on a page. */
export type Server = Hosts | { microsoft: { tenant: string; user: string } };

/** A mail service Lihua knows by the address. */
export type Provider = {
  name: string;
  /** `null` for Microsoft. */
  hosts: Hosts | null;
  /** Where a password for one app is made, if the service wants that kind. */
  passwordPage: string | null;
  /** Which words tell how that is done; `null` where the usual ones do. */
  words: "google" | "apple" | "qq" | "exmail" | "netease" | "qiye" | "feishu" | "lark" | "alibaba" | null;
  /** Whether the address is from a company or school, whose administrator has a say in which apps get to the mail. */
  company: boolean;
  /** Where that administrator lets Lihua in, or reads how to. */
  approval: string | null;
};
export type SignIn = { id: string | null; email: string; name: string; password: string; server: Server };

/** A Lihua server, and whether it takes new people without an invitation. */
export type Lihua = { server: string; open: boolean };
/** Whom the user takes themselves for who comes there: if they have not said, they are new where nobody knows them. */
export type Who = "anybody" | "known" | "new";
/** The Lihua server that this computer has a copy of. */
export type Following = {
  /** Its address, with a slash at the end. */
  server: string;
  /** When it was last heard; as long as there is no trouble it may have been since. */
  heardAt: number | null;
  trouble: Problem | null;
  /** How many things were done here that it has not heard of yet. */
  waiting: number;
};
/** Lets another device in, once. */
export type Code = { code: string; until: number };
/** A device or an agent that the server lets in. */
export type Token = {
  id: string;
  name: string;
  agent: boolean;
  since: number;
  used: number | null;
  /** It is this computer's own. */
  this: boolean;
};

/** What went wrong with a mail server. */
export type Problem = {
  kind:
    // This computer has no connection at all.
    | "offline"
    | "unknown"
    | "unreachable"
    | "private"
    | "lost"
    | "gone"
    | "certificate"
    | "insecure"
    | "password"
    | "noPasswords"
    // These three are about Microsoft. The `host` of the last two is who signed in there.
    | "expired"
    | "noMailbox"
    | "somebodyElse"
    | "noPassword"
    | "keychain"
    | "refused"
    | "tooLarge"
    // Its `host` is the address then.
    | "noSuchAddress"
    | "hidden"
    | "hidesOld"
    | "hasOthers"
    | "interrupted"
    // These are about a Lihua server.
    | "notLihua"
    | "signedOut"
    | "uninvited"
    | "wrongCode"
    | "tooOften"
    | "livesThere"
    | "shut"
    | "stranger"
    | "otherVersion"
    | "other";
  host: string | null;
  /** The server's own words. */
  said: string | null;
  /** The same in English, as the command line says it. */
  text: string;
};

export type Account = {
  id: string;
  email: string;
  name: string;
  label: string;
  color: number;
  /** The id of the one that its letters end with, or `""`. */
  signature: string;
  /** Other addresses its mail comes to, which the user may write from too. */
  aliases: string[];
  /**
   * The user's folders at the mail service, and whether they are labels, of which a letter can have several. A `/` is
   * between the name of one and that of the folder it is in.
   */
  folders: string[];
  labels: boolean;
  agentLevel: Level;
  notify: Notify;
  /** Whether the user signs in to their Lihua server with it, and then has all of the accounts there. */
  signsIn: boolean;
  server: Server | null;
  syncedAt: number | null;
  error: Problem | null;
  /** How far back all of its mail is here, as long as older letters are still to come. */
  reaches: number | null;
  /** How many older letters in Spam and in Deleted only the mail service has. */
  olderSpam: number;
  olderTrash: number;
};

/** Whether its mail is at Microsoft. */
export const isMicrosoft = ({ server }: Account) => server !== null && "microsoft" in server;

export type Note = { text: string; agent: string | null; at: number };

export type Thread = {
  id: string;
  accountId: string;
  place: Place;
  kind: Kind;
  /** Who wrote in it, whoever did last at the end; `""` is the user. */
  senders: string[];
  /** Whom the letter it is listed for went to, if the user wrote that. */
  recipients: string[];
  /** Of whoever wrote last other than the user, or of whom the user wrote to as long as nobody has. */
  address: string;
  subject: string;
  snippet: string;
  date: number;
  unread: boolean;
  pinned: boolean;
  /** The address of the priority sender who wrote last in it, if one did. */
  priority: string | null;
  muted: boolean;
  count: number;
  hasAttachments: boolean;
  laterUntil: number | null;
  /** It is back from there, and nobody has done anything with it since. */
  wokenAt: number | null;
  code: string | null;
  note: Note | null;
  draft: DraftState | null;
  /** The user's folders that some of it is in. */
  folders: string[];
  /** What the last letter about a meeting says, without its notes and guests. The user's own answers are no such letters. */
  meeting: Meeting | null;
  /** When it was put away, for one in Done. */
  doneAt: number | null;
  /** Where a search found what was looked for. Every second piece of the texts is that; they are empty without any. */
  found?: { messageId: string; subject: string[]; text: string[] };
};

/** Whether somebody comes to a meeting. */
export type Answer = "accepted" | "tentative" | "declined";
export type Guest = Person & { answer: Answer | null; /** They may stay away. */ optional: boolean };
export type Meeting = {
  /** What the letter is for: it asks the user to come or tells what has changed, calls it off, or says who comes. */
  method: "request" | "cancel" | "reply";
  /** What it goes by in every letter about it. */
  uid: string;
  /** The one of a series that it is about, by when that was to begin at first. */
  one: number | null;
  title: string;
  /** One that takes whole days begins and ends at midnight in UTC. */
  start: number;
  end: number;
  allDay: boolean;
  /** How it goes on, if it is a series: `dates` are when the next ones begin, or the last one once it is over. */
  repeats: {
    every: "day" | "week" | "month" | "year";
    interval: number;
    /** When the last one begins. */
    until: number | null;
    dates: number[];
  } | null;
  place: string;
  /** Where to join it from afar. */
  link: string | null;
  /** As HTML. */
  notes: string;
  /** The calendar wrote the letter as well, which says no more than this. */
  form: boolean;
  organizer: Person;
  guests: Guest[];
  /** What the user has said to it, or in a reply whoever sent that. */
  answer: Answer | null;
};

export type Attachment = {
  id: string;
  messageId: string;
  name: string;
  mime: string;
  /** Null until all of it was seen once. */
  size: number | null;
  inline: boolean;
  contentId: string | null;
  path: string | null;
};

/** A file, and the letter that it came or went with. */
export type Enclosure = Attachment & {
  threadId: string;
  subject: string;
  from: Person;
  outgoing: boolean;
  date: number;
};

export type Unsubscribe = { url: string | null; mailto: string | null; oneClick: boolean };

export type Message = {
  id: string;
  threadId: string;
  accountId: string;
  from: Person;
  to: Person[];
  cc: Person[];
  bcc: Person[];
  replyTo: Person[];
  subject: string;
  /** Its conversation is called something else, and not only for want of a "Re:". */
  ownSubject: boolean;
  date: number;
  kind: Kind;
  code: string | null;
  snippet: string;
  text: string;
  unread: boolean;
  outgoing: boolean;
  /** How much of its words is on this machine. */
  held: "nothing" | "beginning" | "whole";
  attachments: Attachment[];
  unsubscribe: Unsubscribe | null;
  /** The meeting it is about. */
  meeting: Meeting | null;
  /** Clean HTML for the text view, and the mail it quotes. */
  html: string;
  history: string;
  /** It can be shown as it was sent: it is a page, and all of it is here. */
  page: boolean;
  /** It reads best that way, as a newsletter or a receipt does. */
  designed: boolean;
  /** It shows pictures from the internet. */
  remoteImages: boolean;
  /** Nobody should learn that it was opened: it is spam, or was deleted, or is from somebody who waits to be let in. */
  doubtful: boolean;
};

/** Letters that are printed together, and the language of what is said around them. */
export type Paper = { lang: string; title: string; letters: Leaf[] };

/** One of them: who wrote it when, what else there is to know, and how it is shown. */
export type Leaf = {
  message: string;
  name: string;
  address: string;
  date: string;
  /** What it is about, if the title does not say that. */
  about: string | null;
  facts: string[];
  files: string | null;
  /** As its sender drew it, by its words, by `all` of them with those that it quotes, or by what a calendar says. */
  shows: "page" | "words" | "all" | "notes";
  typed: boolean;
  pictures: boolean;
};

/** A file that goes out with a draft: a copy of the user's, or one that came with a letter. */
export type DraftFile = {
  id: string;
  name: string;
  size: number | null;
  /** How large it is at first where the text shows it. Only a picture that mail programs show has this. */
  picture?: [width: number, height: number];
};

/** What a letter can end with: Markdown, as in a draft, or `html` of the user's own, and the pictures in it. */
export type Ending = { body: string; html: boolean; files: DraftFile[] };

/** One that is kept, and what it says in one line. */
export type Signature = Ending & { id: string; line: string };

export type Write = {
  accountId: string;
  kind: "new" | "reply" | "forward";
  messageId: string | null;
  /** Which of the account's addresses it is written from. */
  from: string;
  to: Person[];
  cc: Person[];
  bcc: Person[];
  subject: string;
  body: string;
  files: DraftFile[];
  /** The id of the signature that was picked for it, or `""` for none. With `null` it ends as its account has it. */
  signature: string | null;
  /** What it says to the meeting that the message asks the user to. */
  answer: Answer | null;
  /** When the user is reminded of it if nobody has answered. */
  remindAt: number | null;
};

export type Draft = Write & {
  id: string;
  /** Another one after every change: it stands for the draft as somebody saw it. */
  version: string;
  threadId: string | null;
  state: DraftState;
  sendAt: number | null;
  agent: string | null;
  reason: string | null;
  feedback: string | null;
  error: Problem | null;
  updatedAt: number;
};

/** A draft as it was seen. */
export type Seen = Pick<Draft, "id" | "version">;

export type Activity = {
  id: string;
  batch: string;
  at: number;
  agent: string | null;
  verb: Verb;
  /** The conversation it is about, or the one that came of a new letter. */
  threadId: string | null;
  draftId: string | null;
  draftKind: Draft["kind"] | null;
  /** The address of whom it is about: a sender, or the one a letter goes to. */
  address: string | null;
  /** The folder that something went into, came out of or lies in. */
  folder: string | null;
  /** What it was done to, as it was called then: a conversation, a sender, a file or a place, or what was searched for. */
  subject: string;
  who: string;
  reason: string | null;
  undoable: boolean;
  undone: boolean;
};

/** It was let in and has not been here yet if it was not `lastSeen` at any time. */
export type Agent = { name: string; level: Level; lastSeen: number | null; recent: number };

/** When somebody looked at the mail, and the newest letter there was: what came after it they have not seen. */
export type Look = { at: number; row: number };

export type Counts = {
  inbox: number;
  /** What of it priority senders wrote and is not pinned. */
  priority: number;
  /** What of the rest people wrote, or is pinned. */
  people: number;
  invitations: number;
  /** These two are without the codes somebody may be waiting for. */
  notices: number;
  newsletters: number;
  old: number;
  unread: number;
  later: number;
  /** When the next of those comes back. */
  back: number | null;
  screener: number;
  drafts: number;
  waiting: number;
  outbox: number;
  /** How many conversations in each of the user's folders are not read yet, for those where there are any. */
  folders: Record<string, number>;
};

/** An app on this computer that opens links with a scheme, and its icon as base 64, which only a Mac tells. */
export type Opener = { scheme: string; icon: string | null };

export type Settings = {
  agents: boolean;
  agentLevel: Level;
  undoSendSeconds: number;
  screener: boolean;
  remoteImages: boolean;
  /** Whether Gravatar is asked for pictures of people. */
  gravatar: boolean;
};

/** What somebody writes with: what is drawn on their stamp, as the inside of an SVG, and the inks it is printed in. */
export type Stamp = { inks: Inks; picture: string };
export type Inks = readonly [key: string, second: string, wash: string, accent: string, paper: string];

export type Contact = {
  address: string;
  name: string;
  received: number;
  sent: number;
  standing: "new" | "known" | "priority" | "blocked";
  kind: Kind | null;
};

/** Where somebody writes from, and whether everybody there is blocked. */
export type Company = { domain: string; blocked: boolean };

/** Whose letters one may look for. With a `domain` it is everybody who writes from that, and this is who does so most. */
export type Correspondent = Contact & { domain: string | null };

/**
 * What is looked for, as Gmail has it: words, and operators such as `from:mei`. Where that is, if the text does not say:
 * in Spam and Deleted, or in all other mail.
 */
export type Sought = { text: string; account: string | null; deleted: boolean; limit: number };
export type Results = {
  /** Up to three that are most likely meant, if there is more than one sees at a glance. */
  best: Thread[];
  /** All others, the newest first. */
  threads: Thread[];
  /** How many more there are where it was not looked for, up to a thousand. */
  elsewhere: number;
  /** What was looked for instead, since there is no word like one of those. */
  instead: string | null;
};

export type Conversation = { thread: Thread; messages: Message[]; drafts: Draft[]; activity: Activity[] };
export type Outcome = { batch: string | null; items: { id: string; subject: string; error?: string }[] };
export type Mailbox = { mailbox: "own" | "sample" | null };

/** What puts letters somewhere else. Those that are muted go to Done. */
export type Move =
  { to: "done" | "inbox" | "spam" | "trash" | "mute" | "unmute" } | { to: "later"; until: number | null };
/** Into one of the user's folders, by its name, which is made if it is `new`, and out of the inbox; or out of it, to Done. */
export type Filing = { to: "file"; folder: string; new: boolean } | { to: "unfile"; folder: string };
export type Change = Move | Filing | { to: "read" | "unread" | "pin" | "unpin" };

export type Happened =
  | { type: "changed" }
  | { type: "arrived"; threadId: string; messageId: string }
  /** A conversation is back that the user had put off until now. */
  | { type: "due"; threadId: string }
  | { type: "progress"; accountId: string; done: number; total: number }
  | { type: "sent"; draftId: string; threadId: string | null }
  | { type: "notSent"; draftId: string; error: Problem }
  /** The server did not do something, and it was taken back here. */
  | { type: "refused"; id: string; why: string }
  /** The same for what the user did to a folder, by the mail server. */
  | { type: "folderRefused"; folder: string; error: Problem }
  | ({ type: "moving" } & Moving);

/**
 * What a phone says of mail by itself, with `%{name}`, `%{code}` and `%{title}` where these go. `locale` also has the hours
 * of the user's clock, as in `en-US-u-hc-h23`, and `mail` is what they find it under in the system's settings. `buttons`
 * has what these are called, and `answers` the letters that leave when somebody is invited and presses one. An iPhone says
 * `undone` of a letter that it does not have yet and cannot fetch when one is pressed.
 */
export type Phrases = Record<
  | "locale"
  | "mail"
  | "stranger"
  | "code"
  | "due"
  | "unanswered"
  | "untitled"
  | "asks"
  | "moves"
  | "cancels"
  | "accepted"
  | "tentative"
  | "declined"
  | "notSent"
  | "unsure"
  | "undone",
  string
> & { buttons: Record<Way, string>; answers: Record<Answer, { subject: string; body: string }> };

/** Whom a face belongs to. A `machine` has a logo, if anything. */
export type Sender = { address: string; machine: boolean };
/** How the user can deal with a letter right where they are told of it. The answers are for an invitation. */
export type Way = "copy" | "welcome" | "block" | Answer | "reply" | "done";
/** What can be done from a notification. One that leads to Lihua brings it to the `front`. */
export type Button = { id: string; label: string; front: boolean };
/** What is told of a letter: who it is from, what it is called, and how it begins. */
export type Notice = {
  id: string;
  title: string;
  subject: string;
  text: string;
  sender: Sender | null;
  buttons: Button[];
  at: number;
  /** The user had put it off until then. */
  back: boolean;
};

/** How far the mail of this computer is on its way to a server: it signs in to `account`, or has so much of it, up to 1. */
export type Moving = { account: string | null; share: number };

type Part = "people" | "invitations" | "codes" | "notices" | "newsletters";
/** With `priority` it is only what comes first, or only the rest. */
type Page = { view: View; account?: string | null; part?: Part; priority?: boolean; limit: number };

const call = <T>(name: string, args: object = {}) => JSON.parse(Mail.call(JSON.stringify({ do: name, ...args }))) as T;

/** Where something lies in the window. */
type Box = { x: number; y: number; width: number; height: number };
const sides = (box?: Box) => (box ? [box.x, box.y, box.width, box.height] : []);

/** Has something changed. */
const order = <T>(name: string, args: object) => call<T>("order", { command: { do: name, ...args } });

/** What went wrong with a server, in the user's language. */
export class Refusal extends Error {
  constructor(readonly problem: Problem) {
    super(explain(problem));
  }
}

/** Like `call`, for what waits for a server. */
const request = async <T>(name: string, args: object = {}) => {
  const said = JSON.parse(await Mail.request(JSON.stringify({ do: name, ...args }))) as
    { answer: T } | { problem: Problem };
  if ("problem" in said) throw new Refusal(said.problem);
  return said.answer;
};

/** The mail on this machine. Every call answers from the local store and throws a sentence the user can read. */
export const engine = {
  open: () => call<Mailbox>("open"),
  /** With the letter that greeted the user, which they have read by then. */
  openSample: (chinese: boolean, subject: string, greeting: string) =>
    call<Mailbox>("openSample", { chinese, subject, greeting }),
  closeSample: () => call<Mailbox>("closeSample"),
  following: () => call<Following | null>("following"),

  accounts: () => call<Account[]>("accounts"),
  counts: (account: string | null) => call<Counts & { look: Look }>("counts", { account }),
  threads: (page: Page) => call<Thread[]>("threads", page),
  search: (what: Sought) => call<Results>("search", what),
  /** The same while the app goes on. */
  seek: async (what: Sought) => JSON.parse(await Mail.search(JSON.stringify(what))) as Results,
  thread: (id: string) => call<Conversation>("thread", { id }),
  /** The same as the list has it, without its letters. */
  head: (id: string) => call<Thread>("head", { id }),
  /** The ways to deal with its newest letter right where the user is told of it, the likeliest first. */
  ways: (id: string) => call<Way[]>("ways", { id }),
  /** Whether what was told is here, be it a conversation or a letter that did not leave. */
  knows: (id: string) => call<boolean>("knows", { id }),
  /** The message as its sender laid it out, as a page that can load nothing but what it is allowed. */
  original: (message: string, images: boolean) => call<string>("original", { message, images }),

  /** Changes threads as they were seen: one that got a new letter since is not put away. */
  act: (change: Change, threads: Thread[]) =>
    order<Outcome>("act", { change, threads: threads.map((thread) => `${thread.id}.${thread.count}`) }),
  sweep: (what: Sweep, account: string | null, look: Look) => call<Outcome>("sweep", { what, account, look }),
  /** What lies there now. */
  thrown: (place: "spam" | "trash", account: string | null) => call<string[]>("thrown", { place, account }),
  /** Deletes that for good, and what only the mail service has there. */
  empty: (place: "spam" | "trash", account: string | null, threads: string[]) =>
    order<null>("empty", { place, account, threads }),
  undo: (id: string) => order<Outcome>("undo", { id }),
  /** These two are also about everybody at a domain, as "@example.com". */
  welcome: (address: string) => order<Outcome>("welcome", { address }),
  block: (address: string) => order<Outcome>("block", { address }),
  /** Has what a sender writes come before all other mail, or lie among it again. */
  prioritize: (address: string) => order<Outcome>("prioritize", { address }),
  deprioritize: (address: string) => order<Outcome>("deprioritize", { address }),
  sort: (address: string, kind: Kind) => order<Outcome>("sort", { address, kind }),
  /** Makes a folder, unless there is one of that name, and says what it is called. */
  makeFolder: (account: string, name: string) => order<string>("makeFolder", { account, name }),
  renameFolder: (account: string, folder: string, name: string) =>
    order<string>("renameFolder", { account, folder, name }),
  /** What is in it stays, in Done if it is nowhere else. */
  dropFolder: (account: string, folder: string) => order<null>("dropFolder", { account, folder }),
  contacts: (text: string) => call<Contact[]>("contacts", { text }),
  correspondents: (text: string, limit: number) => call<Correspondent[]>("correspondents", { text, limit }),
  contact: (address: string) => call<Contact | null>("contact", { address }),
  /** The files that came from them and went to them, newest first. */
  filesWith: (address: string) => call<Enclosure[]>("filesWith", { address }),
  /** Where they write from, if everybody there can be blocked: not at a mail service, nor at the user's own domain. */
  company: (address: string) => call<Company | null>("company", { address }),
  /** The senders the user has turned away, or wants to hear from first. */
  senders: (standing: "blocked" | "priority") => call<Contact[]>("senders", { standing }),
  /** The picture of whoever writes from an address, or the logo of a `company`, and whether `findFace` may know more. */
  face: (address: string, company: boolean) =>
    call<{ picture: string | null; due: boolean }>("face", { address, company }),
  findFace: (address: string, company: boolean) => request<string | null>("findFace", { address, company }),
  /** The stamp of whoever has this address; the user has none here. */
  stamp: (address: string) => call<Stamp>("stamp", { address }),
  /** Has a person shown by a picture, given as base 64, or by none. */
  chooseFace: (address: string, picture: string | null) => call<null>("chooseFace", { address, picture }),
  /** The account and the address of it that somebody knows the user by. */
  knownTo: (address: string) => call<[account: string, address: string] | null>("knownTo", { address }),

  drafts: () => call<Draft[]>("drafts"),
  /** What a letter says, as it goes out: HTML. */
  written: (body: string) => call<string>("written", { body }),
  /** The first words of that, in one line. */
  opening: ({ body, to }: Draft) => call<string>("opening", { body, to }),
  signatures: () => call<Signature[]>("signatures"),
  /** Keeps a new signature, or another version of the one with this `id`. Its pictures are among the files. */
  signWith: (id: string | null, { body, html, files }: Ending) => call<string>("signWith", { id, body, html, files }),
  dropSignature: (id: string) => order<null>("dropSignature", { id }),
  /** What Markdown says there, for the user to go on with as HTML. */
  smallPrint: (body: string) => call<string>("smallPrint", { body }),
  /** How one stands under a letter: what its words are as HTML, or HTML of the user's own as a page. */
  signed: ({ body, html, files }: Ending) => call<string>("signed", { body, html, files }),
  reply: (message: string, all: boolean) => call<Write>("reply", { message, all }),
  forward: (message: string) => call<Write>("forward", { message }),
  /** The letter that says to the organizer of a meeting whether the user comes. */
  answer: (message: string, answer: Answer) => call<Write>("answer", { message, answer }),
  /** Copies a file for a draft to take along. */
  attach: (path: string) => request<DraftFile>("attach", { path }),
  /** Writes a new draft, or one over the version `over`. If that one is gone, what was written is a draft of its own. */
  write: (over: string | null, write: Write) => order<Draft>("write", { over, write }),
  // These are for a draft as it was seen: one that says something else since is left alone.
  send: ({ version }: Seen, at: number | null) => order<Draft>("send", { draft: version, at }),
  decline: ({ version }: Seen, feedback: string) => order<Draft>("decline", { draft: version, feedback }),
  /** Takes back a "no" to what an assistant wrote. */
  reconsider: ({ version }: Seen) => order<Draft>("reconsider", { draft: version }),
  unsend: ({ version }: Seen) => order<Draft>("unsend", { draft: version }),
  discard: ({ version }: Seen) => order<null>("discard", { draft: version }),

  /** What agents did, newest first, and what they read for it too if that is wanted. */
  activity: (readings: boolean, limit: number) => call<Activity[]>("activity", { readings, limit }),
  agents: () => call<Agent[]>("agents"),
  agentLevel: (name: string, level: Level) => order<null>("agentLevel", { name, level }),
  forgetAgent: (name: string) => order<null>("forgetAgent", { name }),

  settings: () => call<Settings>("settings"),
  setSettings: (change: Partial<Settings>) => order<null>("setSettings", { change }),
  updateAccount: (id: string, change: Partial<Account>) => order<null>("updateAccount", { id, change }),
  /** Puts the accounts into this order. New letters leave from the first one. */
  arrangeAccounts: (ids: string[]) => order<null>("arrangeAccounts", { ids }),
  removeAccount: (id: string) => request<null>("removeAccount", { id }),
  /** Reads a time as a person writes it: "tomorrow", "fri 15:00", "3d". */
  when: (text: string) => call<number>("when", { text }),
  refresh: () => call<null>("refresh"),
  /** Where assistants find the `lihua` command once it is installed, and where the app has it; `null` if it has none. */
  command: () => call<{ path: string; installed: boolean; carried: string } | null>("command"),
  installCommand: () => call<null>("installCommand"),

  /** Who opens links with these schemes, for those that anybody does. */
  openers: async (schemes: string[]) => JSON.parse(await Apps.openers(schemes)) as Opener[],
  /** The face of whoever wrote, for the system to show: what stands beside their letters here, as one picture. */
  portrait: (sender: Sender) => request<string | null>("portrait", { sender }),
  /**
   * Deals with a letter from a notification, for somebody who does not see the app: an iPhone wakes it only for that. The
   * letter may have to be fetched from the server first.
   */
  deal: (id: string, way: string) => request<null>("deal", { id, way }),
  /** Has a Mac or a phone tell of something, with that. */
  notify: (notice: Notice, face: string | null) => Apps.notify(JSON.stringify(notice), face),
  /** Has a phone tell of mail by itself while Lihua is not open, in these words. */
  leavePhrases: (phrases: Phrases) => call<null>("leavePhrases", { phrases }),
  /** Has the user's server call this iPhone when there is something to tell. Apple knows it by this. */
  registered: (token: string) => call<null>("registered", { token }),
  /** Takes away what it told of by then and does not wait for the user any more, or that they have open. */
  tidy: (open: string | undefined) => Apps.tidy(open),
  /** Whether links to mail addresses lead here. */
  isMailApp: () => Apps.isMailApp(),
  /** Sees to that. A Mac may ask the user first, and Windows shows them where to choose. */
  becomeMailApp: () => Apps.becomeMailApp(),
  /** Shows a file over the app, on a phone. */
  show: (path: string) => Apps.show(path),
  /**
   * Has a Mac show files over the app: the `first`, a copy of which is at `path`, and the others as the user goes on to
   * them by the arrows. `place` is where it lies in the window. Says which one they have come to that is not here yet, or
   * `null` once they are done. Where they are at that already, it only ends it.
   */
  look: (names: string[], first: number, path: string, place?: Box) => Apps.look(names, first, path, sides(place)),
  /** Brings them that one, or `null` if it could not be had, and says the same. */
  lookOn: (at: number, path: string | null) => Apps.lookOn(at, path),
  /** Letters as a page that can be printed. */
  paper: (paper: Paper) => call<string>("paper", { ...paper }),
  /** Has the system print such a page, or make a PDF of it. On an iPad that comes up beside a `place` in the window. */
  print: (page: string, title: string, place?: Box) => Apps.print(page, title, sides(place)),
  /** Lets the user of a phone say where a copy of a file is to lie. */
  keep: (path: string) => Apps.keep(path),
  /** Puts copies of files among the downloads of an Android phone. */
  keepAll: (paths: string[]) => Apps.keepAll(paths),

  /** What the user of this computer is called. */
  user: () => call<string>("user"),
  /** Draws a code, as an SVG, that a phone reads as `text` with its camera. */
  qr: (text: string) => call<string>("qr", { text }),
  provider: (email: string) => call<Provider | null>("provider", { email }),
  /** Looks for the service or the server behind a domain Lihua does not know. */
  findServer: (email: string) => request<Provider | null>("findServer", { email }),
  /** Tries the password, and keeps the account when the server takes it. */
  signIn: (account: SignIn) => request<Mailbox>("signIn", { account }),
  /**
   * The address of a page at Microsoft for the user to sign in on, in their browser. It sends them back by `link`, or
   * without one to this computer.
   */
  microsoftPage: (email: string, link?: string) => request<string>("microsoftPage", { email, link }),
  /** Waits until they are back from it, unless they are with `link`. `null` if nobody waits for them any longer. */
  fromMicrosoft: (link?: string) => request<SignIn | null>("fromMicrosoft", { link }),
  leaveMicrosoft: () => request<null>("leaveMicrosoft"),

  /** Asks for a Lihua server at an address, the way somebody types it. */
  about: (server: string) => request<Lihua>("about", { server }),
  /** Links this computer to a server, with a mailbox and its password. Somebody new may need an invitation. */
  enter: (server: string, account: SignIn, code: string | null, who: Who) =>
    request<Mailbox>("enter", { server, account, code, who }),
  /** The same with a code from a device that is linked already. */
  join: (server: string, code: string) => request<Mailbox>("join", { server, code }),
  /** Moves the mail to a server that this computer has had to itself. All else has to wait meanwhile. */
  moveIn: (server: string, code: string | null, who: Who) => request<Mailbox>("moveIn", { server, code, who }),
  /** Unlinks it and deletes what it has: once the server has heard of everything, or `anyway`. */
  leave: (anyway: boolean) => request<Mailbox>("leave", { anyway }),
  /** The same after the server has deleted everything too. */
  moveOut: () => request<Mailbox>("moveOut"),
  /** Has nothing here, as for somebody new, or opens what there was before that. */
  beginAnew: (on: boolean) => request<Mailbox>("beginAnew", { on }),
  newCode: () => request<Code>("newCode"),
  tokens: () => request<Token[]>("tokens"),
  /** Gives an agent a token of its own for the server, where it may go as far as `level`. */
  letAgentIn: (name: string, level: Level) => request<{ id: string; token: string }>("letAgentIn", { name, level }),
  revoke: (id: string) => request<null>("revoke", { id }),

  /** Fetches all of these messages, of which not everything is here. */
  download: (messages: string[]) => request<null>("download", { messages }),
  /** Fetches the files among these that only the server has yet, one after the other. */
  fetchFiles: (ids: string[]) => request<null>("fetchFiles", { ids }),
  /** Where the file of a letter or a draft is, after fetching it if it was not here. */
  file: (id: string) => request<string>("file", { id }),
  /** Has a picture as such a file that a letter shows from an address. */
  fetchPicture: (address: string) => request<DraftFile>("fetchPicture", { address }),
  /** Copies such a file to somewhere else. */
  saveFile: (id: string, to: string) => request<null>("saveFile", { id, to }),
  /** Copies several into a folder, where none takes the place of another. */
  saveFiles: (ids: string[], to: string) => request<null>("saveFiles", { ids, to }),
  /** Leaves a mailing list; the page or the `mailto:` address when it takes the user to do it. */
  unsubscribe: (message: string) => request<{ page: string | null }>("unsubscribe", { message }),
  /** Sends what the user could still take back, and stops looking after the mail. */
  finish: () => request<null>("finish"),
};

export const listen = (happened: (event: Happened) => void) =>
  Mail.on((event: string) => happened(JSON.parse(event) as Happened));
