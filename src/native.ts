// The engine's side of the conversation: its types as they come over the
// bridge, and one typed function per call. `ext/lihua-native` answers them.
import { Mail } from "lihua-native";
import { explain } from "./text";

export type Place = "inbox" | "later" | "done" | "screener" | "spam" | "trash";
export type View = Place | "sent";
export type Kind = "person" | "code" | "notice" | "newsletter";
export type Level = "off" | "read" | "triage" | "draft" | "send";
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
  | "mute"
  | "unmute"
  | "note"
  | "draft"
  | "ask"
  | "send"
  | "decline"
  | "welcome"
  | "block"
  | "unsubscribe"
  | "sort";

export type Person = { name: string; address: string };
export type Endpoint = { host: string; port: number; security: "tls" | "starttls" | "plain" };
export type Server = { username: string; imap: Endpoint; smtp: Endpoint; keepsSent: boolean };

/** A mail service Lihua knows by the address. */
export type Provider = {
  name: string;
  /** `null` when it lets apps in only through a sign-in page of its own. */
  server: Server | null;
  /** Where a password for one app is made, if the service wants that kind. */
  passwordPage: string | null;
  /** What else to set on its website, or some mail stays out of sight. */
  advice: "tencent" | "netease" | null;
};
export type SignIn = { id: string | null; email: string; name: string; password: string; server: Server };

/** A Lihua server, and whether it takes new people without an invitation. */
export type Lihua = { server: string; open: boolean };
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
    | "unknown"
    | "unreachable"
    | "private"
    | "lost"
    | "certificate"
    | "insecure"
    | "password"
    | "noPasswords"
    | "noPassword"
    | "keychain"
    | "refused"
    | "hidden"
    | "interrupted"
    // These are about a Lihua server.
    | "notLihua"
    | "signedOut"
    | "uninvited"
    | "wrongCode"
    | "tooOften"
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
  signature: string;
  /** Other addresses its mail comes to, which the user may write from too. */
  aliases: string[];
  agentLevel: Level;
  server: Server | null;
  syncedAt: number | null;
  error: Problem | null;
  /** How far back all of its mail is here, as long as older letters are still to come. */
  reaches: number | null;
};

export type Note = { text: string; agent: string | null; at: number };

export type Thread = {
  id: string;
  accountId: string;
  place: Place;
  kind: Kind;
  /** Who wrote in it, oldest first; `""` is the user. */
  senders: string[];
  recipients: string[];
  address: string;
  subject: string;
  snippet: string;
  date: number;
  unread: boolean;
  pinned: boolean;
  muted: boolean;
  count: number;
  hasAttachments: boolean;
  laterUntil: number | null;
  /** Came back from Later by itself. */
  woken: boolean;
  code: string | null;
  note: Note | null;
  draft: DraftState | null;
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
  /** Clean HTML for the text view, and the mail it quotes. */
  html: string;
  history: string;
  /** Laid out by its sender: a newsletter, a receipt. */
  designed: boolean;
  remoteImages: boolean;
};

/** A file that goes out with a draft: a copy of the user's, or one that came with a letter. */
export type DraftFile = { id: string; name: string; size: number | null };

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
  threadId: string | null;
  draftId: string | null;
  subject: string;
  who: string;
  reason: string | null;
  undoable: boolean;
  undone: boolean;
};

export type Agent = { name: string; level: Level; lastSeen: number; recent: number };

export type Counts = {
  inbox: number;
  machines: number;
  old: number;
  unread: number;
  later: number;
  screener: number;
  drafts: number;
  waiting: number;
  outbox: number;
};

export type Settings = {
  agents: boolean;
  agentLevel: Level;
  undoSendSeconds: number;
  screener: boolean;
  remoteImages: boolean;
};

export type Contact = {
  address: string;
  name: string;
  received: number;
  sent: number;
  standing: "new" | "known" | "blocked";
  kind: Kind | null;
};

export type Conversation = { thread: Thread; messages: Message[]; drafts: Draft[]; activity: Activity[] };
export type Outcome = { batch: string | null; items: { id: string; subject: string; error?: string }[] };
/** What sending a draft led to. `why` says what it waits for, if the user has to say yes first. */
export type Sending = { draft: Draft; why: string | null };
export type Mailbox = { mailbox: "own" | "sample" | null };

export type Change =
  | { to: "done" | "inbox" | "spam" | "trash" | "read" | "unread" | "pin" | "unpin" | "mute" | "unmute" }
  | { to: "later"; until: number | null }
  | { to: "note"; text: string };

export type Happened =
  | { type: "changed" }
  | { type: "arrived"; threadId: string; messageId: string }
  | { type: "progress"; accountId: string; done: number; total: number }
  | { type: "sent"; draftId: string; threadId: string | null }
  | { type: "notSent"; draftId: string; error: Problem }
  /** The server did not do something, and it was taken back here. */
  | { type: "refused"; id: string; why: string };

type Page = { view: View; account?: string | null; machines?: boolean; limit: number; offset?: number };

const call = <T>(name: string, args: object = {}) => JSON.parse(Mail.call(JSON.stringify({ do: name, ...args }))) as T;

/** Has something changed. */
const order = <T>(name: string, args: object) => call<T>("order", { command: { do: name, ...args } });

/** Like `call`, for what waits for a server. What went wrong with one is thrown in the user's language. */
const request = async <T>(name: string, args: object = {}) => {
  const said = JSON.parse(await Mail.request(JSON.stringify({ do: name, ...args }))) as
    { answer: T } | { problem: Problem };
  if ("problem" in said) throw new Error(explain(said.problem));
  return said.answer;
};

/** The mail on this machine. Every call answers from the local store and throws a sentence the user can read. */
export const engine = {
  open: () => call<Mailbox>("open"),
  openSample: (chinese: boolean) => call<Mailbox>("openSample", { chinese }),
  closeSample: () => call<Mailbox>("closeSample"),
  following: () => call<Following | null>("following"),

  accounts: () => call<Account[]>("accounts"),
  counts: (account: string | null) => call<Counts>("counts", { account }),
  threads: (page: Page) => call<Thread[]>("threads", page),
  search: (text: string, account: string | null, limit = 100) => call<Thread[]>("search", { text, account, limit }),
  thread: (id: string) => call<Conversation>("thread", { id }),
  /** The message as its sender laid it out, as a page that can load nothing but what it is allowed. */
  original: (message: string, images: boolean) => call<string>("original", { message, images }),

  /** Changes threads as they were seen: one that got a new letter since is not put away. */
  act: (change: Change, threads: Thread[]) =>
    order<Outcome>("act", { change, threads: threads.map((thread) => `${thread.id}.${thread.count}`) }),
  sweep: (what: "machines" | "old", account: string | null) => call<Outcome>("sweep", { what, account }),
  undo: (id: string) => order<Outcome>("undo", { id }),
  welcome: (address: string) => order<Outcome>("welcome", { address }),
  block: (address: string) => order<Outcome>("block", { address }),
  sort: (address: string, kind: Kind) => order<Outcome>("sort", { address, kind }),
  contacts: (text: string) => call<Contact[]>("contacts", { text }),

  drafts: () => call<Draft[]>("drafts"),
  draft: (id: string) => call<Draft>("draft", { id }),
  reply: (message: string, all: boolean) => call<Write>("reply", { message, all }),
  forward: (message: string) => call<Write>("forward", { message }),
  /** Copies a file for a draft to take along. */
  attach: (path: string) => request<DraftFile>("attach", { path }),
  /** Writes a new draft, or one over the version `over`. If that one is gone, what was written is a draft of its own. */
  write: (over: string | null, write: Write) => order<Draft>("write", { over, write }),
  // These are for a draft as it was seen: one that says something else since is left alone.
  send: ({ version }: Seen, at: number | null) => order<Sending>("send", { draft: version, at }),
  decline: ({ version }: Seen, feedback: string) => order<Draft>("decline", { draft: version, feedback }),
  unsend: ({ version }: Seen) => order<Draft>("unsend", { draft: version }),
  discard: ({ version }: Seen) => order<null>("discard", { draft: version }),

  activity: (agents: boolean, limit = 200) => call<Activity[]>("activity", { agents, limit }),
  agents: () => call<Agent[]>("agents"),
  agentLevel: (name: string, level: Level) => order<null>("agentLevel", { name, level }),
  forgetAgent: (name: string) => order<null>("forgetAgent", { name }),

  settings: () => call<Settings>("settings"),
  setSettings: (change: Partial<Settings>) => order<null>("setSettings", { change }),
  updateAccount: (id: string, change: Partial<Account>) => order<null>("updateAccount", { id, change }),
  removeAccount: (id: string) => request<null>("removeAccount", { id }),
  /** Reads a time as a person writes it: "tomorrow", "fri 15:00", "3d". */
  when: (text: string) => call<number>("when", { text }),
  refresh: () => call<null>("refresh"),
  /** Whether a shell finds the `lihua` command; `null` when this app was built without it. */
  command: () => call<boolean | null>("command"),
  installCommand: () => call<null>("installCommand"),

  provider: (email: string) => call<Provider | null>("provider", { email }),
  /** Looks for the service or the server behind a domain Lihua does not know. */
  findServer: (email: string) => request<Provider | null>("findServer", { email }),
  /** Tries the password, and keeps the account when the server takes it. */
  signIn: (account: SignIn) => request<Mailbox>("signIn", { account }),

  /** Asks for a Lihua server at an address, the way somebody types it. */
  about: (server: string) => request<Lihua>("about", { server }),
  /** Links this computer to a server, with a mailbox and its password. Somebody new may need an invitation. */
  enter: (server: string, account: SignIn, code: string | null) =>
    request<Mailbox>("enter", { server, account, code }),
  /** The same with a code from a device that is linked already. */
  join: (server: string, code: string) => request<Mailbox>("join", { server, code }),
  /** Unlinks it and deletes what it has: once the server has heard of everything, or `anyway`. */
  leave: (anyway: boolean) => request<Mailbox>("leave", { anyway }),
  /** The same after the server has deleted everything too. */
  moveOut: () => request<Mailbox>("moveOut"),
  newCode: () => request<Code>("newCode"),
  tokens: () => request<Token[]>("tokens"),
  /** Gives an agent a token of its own for the server. */
  letAgentIn: (name: string) => request<string>("letAgentIn", { name }),
  revoke: (id: string) => request<null>("revoke", { id }),

  /** Fetches all of a message of which not everything is here. */
  download: (message: string) => request<null>("download", { message }),
  /** Fetches the files among these that only the server has yet, one after the other. */
  fetchFiles: (ids: string[]) => request<null>("fetchFiles", { ids }),
  /** Where the file of a letter or a draft is, after fetching it if it was not here. */
  file: (id: string) => request<string>("file", { id }),
  /** Copies such a file to somewhere else. */
  saveFile: (id: string, to: string) => request<null>("saveFile", { id, to }),
  /** Leaves a mailing list; the page or the `mailto:` address when it takes the user to do it. */
  unsubscribe: (message: string) => request<{ page: string | null }>("unsubscribe", { message }),
  /** Sends what the user could still take back, and stops looking after the mail. */
  finish: () => request<null>("finish"),
};

export const listen = (happened: (event: Happened) => void) =>
  Mail.on((event: string) => happened(JSON.parse(event) as Happened));
