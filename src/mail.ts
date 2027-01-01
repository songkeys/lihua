// The mail as the app shows it: what is on screen, and everything that can be
// done to it. Buttons, menus, keys and the palette all call the functions here.
import {
  announce,
  batch,
  computed,
  context,
  effect,
  Keyboard,
  LayoutAnimation,
  network,
  type Signal,
  signal,
  untracked,
} from "nsh";
import { Window } from "nsh/desktop";
import { t } from "nsh/i18n";
import { confirm } from "../ui/confirm";
import { complain, meanwhile, toast } from "../ui/Toast";
import { desk, deskIn, type Measures, small } from "./desk";
import { around, type Match, matchesIn, saidIn } from "./find";
import {
  type Account,
  type Activity,
  type Agent,
  type Conversation,
  type Counts,
  type Draft,
  engine,
  type Filing,
  type Following,
  type Happened,
  listen,
  type Look,
  type Mailbox,
  type Meeting,
  type Message,
  type Move,
  type Outcome,
  type Place,
  type Results,
  type Seen,
  type Settings,
  type Signature,
  type Sought,
  type Sweep,
  type Thread,
  type Verb,
} from "./native";
import { over } from "./meetings";
import { heardOfDone, lookedAt, setHeardOfDone, setLookedAt } from "./prefs";
import type { Letter } from "./letters";
import {
  beginnings,
  type Filter,
  forgetSearches,
  here,
  isHere,
  keepSearch,
  latest,
  narrowed,
  type Offer,
  offers,
  type Search,
} from "./search";
import { keysOf } from "./shortcuts";
import {
  aloud,
  and,
  asTyped,
  chinese,
  clock,
  day,
  daysAgo,
  explain,
  face,
  moment,
  month,
  nameOf,
  senderOf,
  spaced,
  when,
  writer,
} from "./text";
import { front, nameFor } from "./windows";

export type Page = Exclude<Place, "screener"> | "pinned" | "sent" | "drafts" | "folder" | "activity";

/**
 * What the inbox is made of, in this order: what priority senders wrote, what people did, what asks the user to a meeting,
 * those who write for the first time, and machines.
 */
const parts = ["priority", "people", "invitations", "screener", "notices", "newsletters"] as const;
export type Part = (typeof parts)[number];

/** A thread in the list, and its time as this page tells it. */
type Listed = { type: "thread"; id: string; thread: Thread; at: string };

/** What the list shows, top to bottom. */
export type Row =
  | Listed
  | { type: "draft"; id: string; draft: Draft }
  /** What stands over a part of the list: how much there is of it, and what clears it if that can be done at once. */
  | { type: "label"; id: string; text: string; count?: number; sweeps?: Sweep; at?: string }
  /** Stands for as many more letters of a part, of which the first are here. */
  | { type: "more"; id: string; part: Part; count: number; first: Listed[] }
  /** What may be meant by what the user looks for. */
  | { type: "offer"; id: string; offer: Offer }
  /** A place in the open letter that has it. */
  | { type: "match"; id: string; match: Match };

const PAGE = 100;
/** How many letters of each part the inbox shows at first, so that every part is in reach. */
const FEW: Record<Part, number> = {
  priority: 10,
  people: 30,
  invitations: 4,
  screener: 3,
  notices: 4,
  newsletters: 4,
};
/** That many more are shown right away: a line for them would take as much room. */
const SPARE = 2;

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
export const stored = <T>(value: T) => signal<T>(value, { equals: same });

/** Keeps the old object of whatever did not change, so its row is left alone. */
function keep<T extends { id: string }>(old: readonly T[], next: T[]) {
  const known = new Map(old.map((item) => [item.id, item]));
  return next.map((item) => {
    const was = known.get(item.id);
    return was && same(was, item) ? was : item;
  });
}

export const mailbox = signal<Mailbox["mailbox"]>(null);
/** The server that looks after this mail, if it is not this computer itself. */
export const following = stored<Following | null>(null);
/** Whether that cannot be heard now, so that what is here may be old. */
export const cutOff = computed(() => Boolean(following()?.trouble));
export const page = signal<Page>("inbox");
/** Which of the user's folders is shown, on the page for those. */
export const folder = signal<string | null>(null);
/** What the page is called. */
export const pageName = () => folder() ?? t(`page.${page()}`);
/** The one account shown, or all of them. */
export const account = signal<string | null>(null);
/** What the user searches for: the words they type, `null` while they do not, and what those are narrowed down by. */
export const query = signal<string | null>(null);
export const filters = signal<Filter[]>([]);
/** Whether the keys are where they type that. */
export const typing = signal(false);
/** Whether they look for it in nothing but the open letter. */
export const inside = () => filters().some(isHere);
/** Whether they look for it in Spam and Deleted, which a search leaves out at first. */
const amongDeleted = signal(false);
/** What was found, and what was looked for then. It stays until something else was. */
export const found = signal<(Results & { by: Sought; unclear: boolean }) | null>(null);
export const accounts = stored<Account[]>([]);
export const signatures = stored<Signature[]>([]);
export const agents = stored<Agent[]>([]);
/** What agents changed lately, newest first. */
export const activity = signal<Activity[]>([]);
/** The same with what they read for it, for the page about that, as far back as it is read. */
export const work = signal<Activity[]>([]);
const DEEDS = 200;
const deeds = signal(DEEDS);
/** Whether that is all they ever did, and how to read on if it is not: some read hundreds of letters at a time. */
export const toldAll = () => work().length < deeds();
export function tellMore() {
  deeds.update((n) => n * 2);
  load();
}
export const settings = stored<Settings>({
  agents: true,
  agentLevel: "send",
  undoSendSeconds: 10,
  screener: true,
  remoteImages: true,
  gravatar: true,
});
export const counts = stored<Counts>({
  inbox: 0,
  priority: 0,
  people: 0,
  invitations: 0,
  notices: 0,
  newsletters: 0,
  old: 0,
  unread: 0,
  later: 0,
  back: null,
  screener: 0,
  drafts: 0,
  waiting: 0,
  outbox: 0,
  folders: {},
});
/** How many letters are new, in all accounts the user is told of new mail in. */
export const unread = signal(0);
/** How far the first look at each new account is. */
export const fetching = signal<Record<string, { done: number; total: number }>>({});
/** What lies on the page. The inbox lies in its parts. */
export const threads = signal<Thread[]>([]);
const empty: Record<Part, Thread[]> = {
  priority: [],
  people: [],
  invitations: [],
  screener: [],
  notices: [],
  newsletters: [],
};
const inbox = signal(empty);
/** Those with a sign-in code that somebody is probably waiting for now: they lie on top. */
export const codes = signal<Thread[]>([]);
/** What the numbers in `counts` stand for. */
let look: Look = { at: 0, row: 0 };
/** How many letters of each part of it are shown. */
const most = signal(FEW);
export const drafts = signal<Draft[]>([]);
/** Drafts that were just thrown away, and may be wanted back. */
export const thrown = new Map<string, Seen>();
const limit = signal(PAGE);
/** Changes whenever everything is read anew, for what the engine is only asked where it shows. */
export const loads = signal(0);

/** What is open. */
export const selected = signal<string | null>(null);
/** Whether the user goes through what is written to letters already, so that the next one comes by itself. */
export const goingThrough = signal(false);
const none: ReadonlySet<string> = new Set();
/** Threads picked to be dealt with at once: several, or none. */
const picked = signal(none);
/** A conversation that lies open, the letter in it that it was opened for, and one that came to it since. */
export type Open = Conversation & { main: Message; news?: Message };
/** Where one can lie open. */
export type Spot = {
  /** The name of the window. */
  window: string;
  open: Signal<Open | null>;
  /** Whether the answer that is written to it already was taken out from under it. */
  pulled: Signal<boolean>;
  /** Whether it lies there among what the user sent. Then it is their own letter that they look at. */
  sent: () => boolean;
  desk: () => Measures;
  /** How high each thing there would be with all it says in view: letters by their conversation, others by their name. */
  wants: Signal<Record<string, number>>;
  /** Whether it came up by itself, and nobody turned to it yet. */
  unasked: boolean;
  /** What marks it read once it was there for a moment. */
  reading?: ReturnType<typeof setTimeout>;
};
/** On the desk of the main window, beside the list. */
export const MAIN: Spot = {
  window: "main",
  open: stored<Open | null>(null),
  pulled: signal(false),
  sent: () => outgoing(),
  desk,
  wants: signal({}),
  unasked: false,
};
export const { open: conversation, pulled } = MAIN;
/** What lies open in windows of its own. */
export const apart = signal<Spot[]>([]);
/** Wherever something can lie open. */
export const spots = () => [MAIN, ...apart()];
/** Where one writes to a conversation: in the window that it has to itself, or else in the main one. */
export const spotOf = (threadId: string | null) => apart().find(({ open }) => open()!.thread.id === threadId) ?? MAIN;
/** Wherever a conversation lies open. */
export const showing = (threadId: string | null) => spots().filter(({ open }) => open()?.thread.id === threadId);
/** What the user has before them, unless they are in a window that is for something else. */
export const facing = () => spots().find(({ window }) => window === front());
/** Where a letter lies, for whatever is shown in it. */
export const Here = context(MAIN);
/** Whether something lies over it. Only what is written knows that, and builds on this. */
let covered = (): unknown => null;
export const coverWith = (what: typeof covered) => (covered = what);
/** The one that can be read, as nothing does. */
export const legible = () => (covered() ? null : conversation());
/** Whether a letter only tells somebody if the user comes to a meeting. That shows where they were asked. */
const tells = ({ outgoing, meeting }: Message) => outgoing && meeting?.method === "reply";
/** What lies under the main letter, from the newest on. */
export const others = ({ messages, main }: Open) =>
  messages.filter((one) => one.id !== main.id && !tells(one)).reverse();

export const accountOf = (id: string) => accounts().find((a) => a.id === id);
/** Whether an address is one of the user's own. */
export const isUser = (address: string) =>
  accounts().some(({ email, aliases }) => [email, ...aliases].includes(address.toLowerCase()));
/** Whether it is for the user to say if they come to a meeting. */
export const asks = (meeting: Meeting | null): meeting is Meeting =>
  meeting?.method === "request" && !isUser(meeting.organizer.address) && !over(meeting);
/** Whether somebody else than the user wrote in a thread. In the user's name anybody can write, so that says nothing. */
export const fromOthers = (thread: Thread) => writer(thread) !== undefined && !isUser(thread.address);
/** The accounts whose letters are shown. */
export const inView = () => accounts().filter(({ id }) => !account() || id === account());
const byName = (a: string, b: string) => a.localeCompare(b);
/** The user's own folders there, by name: what goes by the same one in several accounts lies in one. */
export const folders = computed(() => [...new Set(inView().flatMap((one) => one.folders))].sort(byName));
/** Those of them that older letters are still to come to. */
export const filling = computed(() => inView().filter(({ reaches }) => reaches !== null));
const own = computed(() => drafts().filter((draft) => !account() || draft.accountId === account()));
/** Drafts agents wrote that wait for the user's word. */
export const waiting = computed(() => own().filter(({ state }) => state === "waiting"));
/** Those of them that came since the user last looked at what agents do. */
export const asking = computed(() => waiting().filter(({ updatedAt }) => updatedAt > Number(lookedAt())));
/** The others: letters the user left unfinished or that leave later, and those an agent writes again. */
const unfinished = computed(() => own().filter(({ state }) => state !== "waiting"));
/** All that lies in Drafts: what waits for the user comes before what they left unfinished. */
const kept = computed(() => [...waiting(), ...unfinished()]);
/** Whether a letter did not get through and waits for the user. */
export const stuck = (draft: Draft) => draft.state === "failed" || draft.state === "unsure";
/** Those: they come back like mail that could not be delivered. */
export const failed = computed(() => own().filter(stuck));

/** What agents put out of the way since the user last looked. */
export const tidied = computed(() =>
  activity().filter(({ verb, at, undone }) => !undone && at > Number(lookedAt()) && tidying.includes(verb)),
);
export const tidying: Verb[] = ["done", "later", "file", "spam", "trash"];

/** Whether the list has what the user sent, each with their own words and the day they wrote them. */
export const outgoing = computed(() => page() === "sent" && query() === null);

const row = (thread: Thread): Listed => ({ type: "thread", id: thread.id, thread, at: when(thread.date) });
const written = (draft: Draft): Row => ({ type: "draft", id: draft.id, draft });

/**
 * What is searched for, as the engine reads it; empty while there is nothing to go by. An operator that was begun says
 * nothing before there is something after it.
 */
export const wanted = () => {
  if (query() === null || inside()) return "";
  const words = asTyped(query()!)
    .replace(/(^|\s)-?\w+:$/, "")
    .trim();
  return [...filters().map(({ text }) => text), words].filter(Boolean).join(" ");
};

/** How many older letters only the mail service has, where one looks: of what was thrown away, the newest come here. */
export const beyond = computed(() => {
  const at = (where: Page) => (query() === null ? page() === where : found()?.by.deleted);
  const older = (one: Account) => (at("spam") ? one.olderSpam : 0) + (at("trash") ? one.olderTrash : 0);
  return inView().reduce((all, one) => all + older(one), 0);
});

/** A part of the inbox under its name, and what stands for the rest of it. */
function section(part: Part): Row[] {
  const all = inbox()[part];
  const count = counts()[part];
  const shown = count > most()[part] + SPARE ? all.slice(0, most()[part]) : all;
  const rest = count - shown.length;
  const first = all.slice(shown.length).map(row);
  const sweeps = part === "priority" || part === "people" || part === "screener" ? undefined : part;
  // What is pinned lies among the letters from people, before all others. Whoever is new waits where they are.
  const pinned = part === "people" ? shown.filter((thread) => thread.pinned) : [];
  const others = shown.slice(pinned.length);
  // That people wrote the letters on top goes without saying.
  const named = part !== "people" || pinned.length > 0 || inbox().priority.length > 0;
  return [
    ...(pinned.length ? [{ type: "label", id: "label pinned", text: t("part.pinned") } as const] : []),
    ...pinned.map(row),
    ...(named && others.length
      ? [{ type: "label", id: `label ${part}`, text: t(`part.${part}`), count: count - pinned.length, sweeps } as const]
      : []),
    ...others.map(row),
    ...(rest > 0 ? [{ type: "more", id: `more ${part}`, part, count: rest, first } as const] : []),
  ];
}

const searching = computed(() => query() !== null);
/** While the user searches: the letters of the open conversation as they lie there, and every place that has it. */
const letters = computed(() => {
  const open = searching() && conversation();
  return open ? [open.main, ...others(open)] : [];
});
const said = computed(() => saidIn(letters()));
const places = computed(() => (query()?.trim() ? matchesIn(said(), asTyped(query()!)) : []));
/** These, as long as nothing else is looked through. */
export const matches = () => (inside() ? places() : []);
/** How many there are to go to once it is that letter alone. That is said over it: what was found in the list lies still. */
export const ahead = () => (legible() && !inside() ? places().length : 0);

/** To look through the open letter alone. */
function closer(): Offer[] {
  if (!legible()) return [];
  const shortcut = keysOf("search")[0] ?? undefined;
  return [{ id: "here", label: t("find"), icon: "text-search", shortcut, words: "", filters: [here()] }];
}

/** What may be meant by what was typed, or what to begin with. */
const offered = computed(() => {
  if (query() === null || inside()) return [];
  if (!query()!.trim() && !filters().length) return [...closer(), ...beginnings()];
  return offers({ words: asTyped(query()!), filters: filters() }, folders());
});
/**
 * Which of these the arrow keys are at: none of them to begin with, and beyond them all once it is what was found. In the
 * open letter it is one of its places.
 */
const reached = signal(-1);
export const isAt = (one: Offer | Match) => (inside() ? matches() : offered())[reached()] === one;
/** Whether they are at something that may be meant. */
export const atOffer = () => !inside() && offered().some(isAt);
/** The place in the open letter that one went to, and how often one went to any. */
const there = () => matches()[reached()];
export const went = signal(0);
/** Which of those times one last came to such a place there, and 0 before that. */
export const came = (at: Spot, to: (place: Match) => boolean) =>
  computed((last: number | undefined) => {
    const now = went();
    const place = at === MAIN && untracked(there);
    return place && to(place) ? now : (last ?? 0);
  });

/** What stands in the list while the user searches: what they may mean, and then what was found. */
function searched(): Row[] {
  const under = (text: string | null | undefined, rows: Row[]): Row[] =>
    text && rows.length ? [{ type: "label", id: `label ${text}`, text }, ...rows] : rows;
  const offer = (one: Offer): Row => ({ type: "offer", id: `offer ${one.id}`, offer: one });
  if (!wanted() && !query()!.trim()) {
    const those = (are: (one: Offer) => unknown) => offered().filter(are).map(offer);
    return [
      ...those(({ filters }) => filters.some(isHere)),
      ...under(
        t("search.recent"),
        those(({ icon }) => icon === "clock"),
      ),
      ...under(
        t("search.people"),
        those(({ who }) => who),
      ),
    ];
  }
  const { best, threads, instead } = found() ?? { best: [], threads: [], instead: null };
  // The filters show already, and are not spelt wrong.
  const words =
    instead &&
    filters()
      .reduce((text, one) => text.replace(one.text, ""), instead)
      .trim();
  const other = words && t("search.instead", { text: words });
  const newest = (best.length || offered().length) && t("search.newest");
  return [
    ...offered().map(offer),
    ...under(other || t("search.best"), best.map(row)),
    ...under((!best.length && other) || newest || null, threads.map(row)),
  ];
}

/** The places in the open letter, under whoever wrote that part of the conversation. */
const within = () =>
  letters().flatMap((letter): Row[] => {
    const found = matches().filter(({ message }) => message === letter.id);
    if (!found.length) return [];
    const text = letter.outgoing ? t("me") : senderOf(letter);
    return [
      { type: "label", id: `label ${letter.id}`, text, count: found.length, at: moment(letter.date) },
      ...found.map((match): Row => ({ type: "match", id: match.id, match })),
    ];
  });

export const rows = computed<Row[]>(() => {
  if (inside()) return within();
  if (query() !== null) return searched();
  switch (page()) {
    case "drafts":
      return kept().map(written);
    case "inbox":
      return [...failed().map(written), ...codes().map(row), ...parts.flatMap(section)];
    case "later":
      return dated(threads(), (thread) => thread.laterUntil);
    default:
      return dated(threads(), (thread) => thread.date);
  }
});

/** Whether the first mail is still on its way: a server only says when it is there, not how far it is. */
export const arriving = computed(
  () =>
    mailbox() === "own" &&
    ((following() !== null && !following()!.heardAt) || accounts().some(({ syncedAt }) => syncedAt === null)),
);

/** Whether the inbox is what one looks at, and not something found. */
export const home = () => page() === "inbox" && query() === null;
/** By what the list knows a letter. One that is pinned or comes first now comes up in that part, and is gone where it was. */
export const known = ({ id, pinned, priority }: Thread) =>
  home() && (pinned || priority) ? `${pinned ? "pinned" : "priority"} ${id}` : id;
/** Whether it is what was not sent yet. */
export const amongDrafts = () => page() === "drafts" && query() === null;

/** Whether there is nothing in the inbox. In the end that is what one works for. */
const cleared = computed(() => home() && !rows().length && mailbox() !== null && !arriving());
/** Whether there is nothing left that waits for the user either. */
export const allDone = computed(() => cleared() && !waiting().length);

/** The threads that were picked, in the order of the list. */
export const picks = computed<Thread[]>(() =>
  picked().size ? rows().flatMap((row) => ("thread" in row && picked().has(row.id) ? [row.thread] : [])) : [],
);

/** What can be opened, in the order of the list, and also what is folded away in it. */
export type Stop = Extract<Row, { type: "thread" | "draft" }>;
const stops = () =>
  rows().flatMap((row): Stop[] =>
    row.type === "more" ? row.first : row.type === "thread" || row.type === "draft" ? [row] : [],
  );

/** Whether a row is the first one, over which there are only headings. */
export const isTopmost = (index: number) =>
  rows()
    .slice(0, index)
    .every(({ type }) => type === "label");

/** What is open when a row is: an answer lies with the letter it is for. */
const opens = (row: Stop) => (row.type === "draft" && row.draft.kind === "reply" ? row.draft.threadId : null) ?? row.id;

/** Whether a row is the open one, or among those that were picked. */
export const isOn = (row: Stop) => (picked().size || choosing() ? picked().has(row.id) : selected() === opens(row));

/** At most this many letters lie on the desk at once, or are on their way. */
const SPREAD = 5;
/** Those that were picked, as far as they lie on the desk: the last of them on top. */
export const spread = computed(() => picks().slice(-SPREAD));

/** Whether something in the list opens this. */
export const inList = (id: string | null | undefined) => stops().some((row) => opens(row) === id);

/** Where the open letter is in the list. */
const place = () => stops().findIndex((row) => opens(row) === selected());

/** The letters that come after the open one, as many as lie under it. */
export const next = computed(() => {
  const at = place();
  return at < 0 || picked().size ? [] : stops().slice(at + 1, at + 3);
});

/** The thread that is opened when the open one is dealt with: the one after it, or before it at the end. */
export const after = computed(() => {
  const row = next()[0] ?? (picked().size ? undefined : stops()[place() - 1]);
  return row?.type === "thread" ? row.id : null;
});

/** Threads under the days they belong to, then last week, and months once they are old. */
function dated(threads: Thread[], at: (thread: Thread) => number | null) {
  const out: Row[] = [];
  let last = "";
  for (const thread of threads) {
    const time = at(thread);
    const ago = time === null ? 0 : daysAgo(time);
    const near = time !== null && Math.abs(ago) < 7;
    const label =
      time === null ? t("later.answer") : near ? day(time) : ago > 0 && ago < 14 ? t("time.lastWeek") : month(time);
    if (label !== last) out.push({ type: "label", id: `label ${label}`, text: label });
    last = label;
    out.push({ ...row(thread), at: near ? clock(time) : when(time ?? thread.date) });
  }
  return out;
}

/** What is looked for, and where. */
const sought = (): Sought => ({ text: wanted(), account: account(), deleted: amongDeleted(), limit: limit() });

/** Shows what was found. It is `null` if the words cannot be read, such as `is:sunny`. */
function tell(results: Results | null, by: Sought) {
  const { best, threads, ...rest } = results ?? { best: [], threads: [], elsewhere: 0, instead: null };
  const was = [...(found()?.best ?? []), ...(found()?.threads ?? [])];
  found.set({ ...rest, best: keep(was, best), threads: keep(was, threads), by, unclear: !results });
}

/** Looks for something while the app goes on. What was found before stays in the list until then. */
const seek = latest(
  (by: Sought) => engine.seek(by).catch(() => null),
  (results, by) =>
    batch(() => {
      // They may have turned away meanwhile.
      if (!same(by, sought())) return;
      tell(results, by);
      if (!selected() && !picked().size) openFirst();
    }),
);
let seeking: Promise<void> | undefined;

/** How long after the last key the open letter goes to the first place that was found in it. */
const PAUSE = 300;
let pausing: ReturnType<typeof setTimeout> | undefined;

/** Looks for what is asked for now, from the top. */
function lookAgain() {
  limit.set(PAGE);
  reached.set(-1);
  clearTimeout(pausing);
  if (inside()) pausing = setTimeout(() => reached() < 0 && walk(1), PAUSE);
  if (wanted()) seeking = seek(sought());
  else found.set(null);
}

function findNow(what: Sought) {
  try {
    return engine.search(what);
  } catch {
    return null;
  }
}

/** Reads everything on screen again. The engine answers from its store, in a few milliseconds. */
export function load() {
  if (!mailbox()) return;
  batch(() => {
    const shown = page();
    const before = selected();
    const goOn = goingOn();
    following.set(engine.following());
    accounts.set(engine.accounts());
    signatures.set(engine.signatures());
    // The folder on show may be gone, or be one of an account that is not shown any more.
    if (folder() && !folders().includes(folder()!)) return go("inbox");
    settings.set(engine.settings());
    agents.set(engine.agents());
    const { look: now, ...numbers } = engine.counts(account());
    look = now;
    counts.set(numbers);
    const quiet = accounts().filter(({ notify }) => notify === "nothing");
    const all = account() ? engine.counts(null) : numbers;
    unread.set(quiet.reduce((rest, { id }) => rest - engine.counts(id).unread, all.unread));
    drafts.set(
      keep(
        drafts(),
        engine.drafts().filter((d) => !thrown.has(d.id)),
      ),
    );
    const told = (readings: boolean, limit: number) => (agents().length ? engine.activity(readings, limit) : []);
    activity.set(keep(activity(), told(false, DEEDS)));
    if (shown === "activity") {
      work.set(keep(work(), told(true, deeds())));
      setLookedAt(String(Date.now()));
    }
    if (query() !== null) {
      if (wanted()) tell(findNow(sought()), sought());
    } else if (shown === "inbox") {
      const of = (part: Part) => {
        const list = { account: account(), limit: most()[part] + SPARE };
        if (part === "screener") return engine.threads({ ...list, view: part });
        // What comes first lies in no other part.
        const what = part === "priority" ? { priority: true } : { part, priority: false };
        return engine.threads({ ...list, view: "inbox", ...what });
      };
      const waited = { view: "inbox", account: account(), part: "codes", priority: false, limit: PAGE } as const;
      codes.set(keep(codes(), engine.threads(waited)));
      inbox.set(Object.fromEntries(parts.map((part) => [part, keep(inbox()[part], of(part))])) as typeof empty);
    } else if (shown === "drafts" || shown === "activity") threads.set([]);
    else {
      const view = shown === "folder" ? { folder: folder()! } : shown;
      threads.set(keep(threads(), engine.threads({ view, account: account(), limit: limit() })));
    }
    read(before);
    for (const at of apart()) readAt(at);
    // The mail service may have cleared it. Nobody turned to the next one, so that stays unread.
    if (before && !selected()) goOn(new Set([before]), Infinity);
    if (!selected() && !picked().size) openFirst();
    loads.update((n) => n + 1);
  });
  if (asked) answered(asked);
}

/** The accounts as they were when the user asked for new mail, and what takes the word about it away. */
let asked: { before: Account[]; hide: () => void } | null = null;

/** The accounts that are not in trouble. The others have their own word under the letters. */
const well = () => (cutOff() ? [] : accounts().filter(({ error }) => !error));

/** Looks for new mail now. It comes by itself, but some servers are a minute or two late to say so. */
export function fetchMail() {
  engine.refresh();
  if (!well().length) return;
  asked?.hide();
  asked = { before: accounts(), hide: toast(t("said.fetching"), undefined, 30_000) };
}

/** Says so once every account has been looked at since. When that was is no use: a server goes by its own clock. */
function answered({ before, hide }: NonNullable<typeof asked>) {
  const last = new Map(before.map(({ id, syncedAt }) => [id, syncedAt]));
  if (well().some(({ id, syncedAt }) => syncedAt === last.get(id))) return;
  asked = null;
  hide();
  if (well().length && well().length === accounts().length) toast(t("said.fetched"), undefined, 2500);
}

/** The letter a search found in a thread, as long as that lies among what was found. */
const foundIn = (id: string) =>
  rows().flatMap((row) => ("thread" in row && row.id === id ? [row.thread.found?.messageId] : []))[0];

/**
 * Whether it is a letter of the user's own that lies on top of a conversation. The newest one does, whoever wrote it. But
 * among what the user sent it is theirs that one looks for, and an invitation has the card with it that it is answered on.
 */
export const ownOnTop = (thread: Thread) => outgoing() || (thread.senders.at(-1) === "" && !asks(thread.meeting));

/** A conversation as it is opened `at` one of its letters, or as it stays open after it was `before`. */
export function unfolded(id: string, at = foundIn(id), before?: Open | null): Open {
  const open = engine.thread(id);
  const { messages, thread } = open;
  const own = ownOnTop(thread);
  const newest = messages.findLast((one) => one.outgoing === own && (outgoing() || !tells(one))) ?? messages.at(-1)!;
  const main = messages.find((message) => message.id === at) ?? newest;
  // Whoever looks at what they sent may not know that there is an answer.
  const there = new Set(before?.messages.map((message) => message.id));
  const isNew = ({ id }: Message) => (before ? id === before.news?.id || !there.has(id) : outgoing());
  const news = messages.findLast((one) => one.unread && one !== main && isNew(one));
  return { ...open, main, news };
}

/** Loads the open conversation, and stays at the letter it was opened `at`, whatever is written to it since. */
function read(id: string | null, at?: string) {
  if (!id || picked().size || drafts().some((draft) => draft.id === id)) return conversation.set(null);
  const before = conversation()?.thread.id === id ? conversation() : null;
  try {
    conversation.set(unfolded(id, at ?? before?.main.id, before));
  } catch {
    batch(() => {
      selected.set(null);
      conversation.set(null);
    });
  }
}

/** The same in a window that a conversation has to itself. That goes with it. */
function readAt(at: Spot) {
  const before = at.open()!;
  try {
    at.open.set(unfolded(before.thread.id, before.main.id, before));
  } catch {
    shut((one) => one === at);
  }
}

/** Whether the list has all there is, and does not go on further down. The inbox has a line for that in each part. */
export function whole() {
  if (query() === null) return home() || threads().length < limit();
  const { best = [], threads: others = [] } = found() ?? {};
  return best.length + others.length < limit();
}

export function more() {
  if (whole()) return;
  limit.update((n) => n + PAGE);
  load();
}

/** Shows more of a part of the inbox. */
export function unfold(part: Part) {
  most.update((now) => ({ ...now, [part]: now[part] + PAGE }));
  load();
}

/** Unfolds the part of the inbox that has a letter folded away, for the list to show what is open. */
function uncover(id: string) {
  for (const row of rows()) if (row.type === "more" && row.first.some((one) => one.id === id)) unfold(row.part);
}

/** How long a letter has to be open to count as read: once the user turned to it, and once it came up after another. */
const SEEN = 700;
const PASSED = 2500;

/** Changes whenever the user turns to a letter themselves. */
export const turned = signal(0);

type How = {
  at?: string;
  out?: boolean;
  through?: boolean;
  /** After how long it counts as read: never by itself, if nobody asked for it. */
  seen?: number;
  /** Whether the keys stay with the field the letter was found with. */
  typing?: boolean;
  /** Whether the list stays where it is, for whoever pressed something in it. */
  still?: boolean;
};
/** Whether it did when the user turned to a letter last. */
export let still = false;

/**
 * Opens a thread, or a draft by itself. A thread is marked read once it had a moment to be seen. It is opened `at` one of
 * its letters, if not at the newest. `out` takes out the answer that is written to it, as is done at once with one that
 * did not get through.
 */
export function select(id: string | null, how: How = {}) {
  const { at, out = false, through = false, seen = SEEN, typing = false } = how;
  still = how.still ?? false;
  // What is looked for in one letter is not looked for in the next.
  if (inside() && !id) endSearch();
  else if (inside() && id !== selected()) search(null);
  // What the assistants did leaves no room for a letter, but what was found from there does.
  if (id && page() === "activity" && query() === null) go("inbox");
  // From here the keys are for the letter.
  if (id && !typing && seen === SEEN) Keyboard.dismiss();
  if (id && seen === SEEN) turned.update((n) => n + 1);
  anchor = null;
  MAIN.unasked = seen === Infinity;
  if (id && !typing && seen === SEEN && wanted()) keepSearch({ words: query()!, filters: filters() });
  batch(() => {
    if (id) uncover(id);
    picked.set(none);
    choosing.set(false);
    selected.set(id);
    read(id, at);
    pulled.set(out || bounced(id));
    goingThrough.set(through);
  });
  see(MAIN, seen);
}

/** Whether an answer to it did not get through. */
const bounced = (id: string | null) => failed().some((draft) => draft.threadId === id);

/**
 * Opens a thread in a window of its own, as `select` does beside the list. One that has a window already comes to the
 * front.
 */
export function openApart(id: string, { at, out = false }: How = {}) {
  const there = spotOf(id);
  if (there !== MAIN) {
    if (out) there.pulled.set(true);
    return Window.get(there.window)?.focus();
  }
  const window = nameFor(
    "mail",
    apart().map((one) => one.window),
  );
  const sent = outgoing();
  const spot: Spot = {
    window,
    open: stored<Open | null>(unfolded(id, at)),
    pulled: signal(out || bounced(id)),
    sent: () => sent,
    desk: deskIn(window),
    wants: signal({}),
    unasked: false,
  };
  apart.set([...apart(), spot]);
  see(spot, SEEN);
}

/** Closes such windows. */
export function shut(which: (at: Spot) => boolean) {
  const gone = apart().filter(which);
  for (const { reading } of gone) clearTimeout(reading);
  if (gone.length) apart.set(apart().filter((at) => !gone.includes(at)));
}

/** Marks the letter read that is open there, once it was that long. */
function see(at: Spot, after: number) {
  clearTimeout(at.reading);
  const open = at.open()?.thread;
  // Among what the user sent it is their own letter that is open, and not what came back.
  if (!open?.unread || at.sent() || after === Infinity) return;
  at.reading = setTimeout(() => attempt(() => engine.act({ to: "read" }, [open])), after);
}

/** The user turned to a letter that came up by itself, so it counts as any other from here on. */
export function attend(at: Spot) {
  if (!at.unasked) return;
  at.unasked = false;
  see(at, SEEN);
}

/** Whether a draft unfolds where one turns to it. What the user only began goes on once they ask for that. */
export const takenOut = (draft: Draft) => draft.state !== "editing";

/** Opens what a row stands for. */
const open = (row: Stop, how: How = {}) =>
  select(opens(row), { out: row.type === "draft" && takenOut(row.draft), ...how });

/**
 * There is always a letter open, as long as there is one. The first comes up by itself, and stays unread at that. Where
 * there is only room for the list or a letter, one is in the list until one takes one up.
 */
function openFirst() {
  if (small()) return;
  const [first] = stops();
  if (first) open(first, { seen: Infinity });
}

/** Turns to another letter of the conversation that is open there. */
export function turnWithin(at: Spot, letter: string) {
  const { thread } = at.open()!;
  if (at === MAIN) return select(thread.id, { at: letter, out: pulled(), through: goingThrough() });
  at.open.set(unfolded(thread.id, letter, at.open()));
  see(at, SEEN);
}

/** Turns to one that came to it meanwhile. Gives whether there was one. */
export function catchUp(at: Spot) {
  const news = at.open()?.news;
  if (news) turnWithin(at, news.id);
  return news !== undefined;
}

/** Where a range of picked threads began. */
let anchor: string | null = null;

const threadIds = () => rows().flatMap((row) => ("thread" in row ? [row.id] : []));

/** Whether a press on a letter picks it, for whoever has no keys to say so. */
export const choosing = signal(false);

/** Whether letters are picked by hand, for which even one alone counts: on a phone they are never picked otherwise. */
const oneByOne = () => small() || choosing();

/** Takes several threads in hand; one alone is simply opened, unless more are to come to it. */
function pick(ids: string[], last: string | null) {
  if (ids.length < (oneByOne() ? 1 : 2)) return select(ids[0] ?? null);
  clearTimeout(MAIN.reading);
  batch(() => {
    picked.set(new Set(ids));
    selected.set(last);
    conversation.set(null);
  });
}

/** Picks a thread beside what is open or picked already, or puts it back. */
export function pickAlso(id: string) {
  const ids = new Set(picked().size || choosing() ? picked() : threadIds().filter((other) => other === selected()));
  if (!ids.delete(id)) ids.add(id);
  // The last one stays open.
  pick(ids.size || oneByOne() ? [...ids] : [id], id);
  anchor = id;
}

/** Lets go of those that were picked, and leaves the last of them open. */
export const letGo = () => select(small() ? null : (picks().at(-1)?.id ?? selected()));

/** Picks everything from where the range began to this thread. */
export function pickTo(id: string) {
  const all = threadIds();
  const from = all.indexOf(anchor ?? selected() ?? "");
  const to = all.indexOf(id);
  if (from < 0) return select(id);
  pick(all.slice(Math.min(from, to), Math.max(from, to) + 1), id);
  anchor = all[from];
}

/** Moves the end of the range by one. */
export function stretch(by: number) {
  const all = threadIds();
  const from = all.indexOf(selected() ?? "");
  if (all[from] && all[from + by]) pickTo(all[from + by]);
}

/** Picks all there is on the page. The parts of the inbox unfold for it, so that one sees what is picked. */
export function pickAll() {
  for (const row of rows()) if (row.type === "more") unfold(row.part);
  const all = threadIds();
  if (all.length) pick(all, all.find((id) => id === selected()) ?? all[0]);
}

/** Turns to a page: for the user's folders, to the one of that name. */
export function go(to: Page, name: string | null = null) {
  // The list of what the assistants did has the whole desk, and what else lies there makes room for it.
  if (page() !== to && [page(), to].includes("activity")) glide(to === "activity" ? 0 : undefined);
  batch(() => {
    page.set(to);
    folder.set(name);
    query.set(null);
    filters.set([]);
    amongDeleted.set(false);
    found.set(null);
    limit.set(PAGE);
    most.set(FEW);
    select(null);
    load();
  });
  // The user may have written in another mail program just now.
  if (to === "drafts") engine.refresh();
}

/** Opens a thread on the page it is on, `at` one of its letters if not at the newest. */
export function reveal(id: string, at?: string) {
  const { thread } = engine.thread(id);
  batch(() => {
    if (account() !== thread.accountId) account.set(null);
    go(strange(thread) ? "inbox" : (thread.place as Page));
    select(id, { at });
  });
}

export function onlyAccount(id: string | null) {
  batch(() => {
    account.set(account() === id ? null : id);
    limit.set(PAGE);
    most.set(FEW);
    select(null);
    load();
  });
}

/**
 * Lists what is found in the place of the page. What is open stays, for as long as one only looks. A search that is begun
 * on Spam or Deleted looks there, until the user turns to all other mail. Any other goes back to that with every word.
 */
export function search(text: string | null, there = ["spam", "trash"].includes(page())) {
  batch(() => {
    if (text === null) filters.set([]);
    if (text === null || !there || !query()) amongDeleted.set(text !== null && there);
    query.set(text);
    if (picked().size) letGo();
    lookAgain();
    if (text === null) load();
  });
}

/** Heard every time the keys go back to the field: at the end of what is there, or to write `over` it. */
export const recalled = signal({ over: false }, { equals: false });
/** Begins a search, or another one. Once more while one types, it is for the open letter alone, or for all mail again. */
export function find() {
  if (query() === null) search("");
  else if (!typing() || !legible()) recalled.set({ over: true });
  else if (inside()) toggle(here());
  else findHere();
}
/** Looks for something in the open letter. */
export const findHere = () => take({ words: query() ?? "", filters: [here()] });

/** What was looked for before that was for the open letter alone. */
let outside: Search | null = null;

/** Looks for what was offered. */
export const take = ({ words, filters: by }: Search) =>
  batch(() => {
    if (!inside()) outside = wanted() ? { words: query()!, filters: filters() } : null;
    filters.set(by);
    search(words);
    recalled.set({ over: false });
  });

/** Ends the search. Whoever looked through the open letter alone is back at what they had found before, if anything. */
export const endSearch = () =>
  batch(() => {
    const before = inside() ? outside : null;
    if (before) filters.set(before.filters);
    search(before?.words ?? null);
    // On a phone the letter lies over what was found, and over the field.
    if (small()) Keyboard.dismiss();
  });

/** Narrows the search down to what goes with these. */
export const narrow = (by: Filter[]) =>
  batch(() => {
    if (picked().size) letGo();
    filters.set(by);
    lookAgain();
    recalled.set({ over: false });
  });
/** Whether it is narrowed down by this. */
export const isOnly = ({ text }: Filter) => filters().some((one) => one.text === text);
export const toggle = (filter: Filter) =>
  narrow(isOnly(filter) ? filters().filter(({ text }) => text !== filter.text) : narrowed(filters(), filter));

/** Turns between what was found in Spam and Deleted and what was found in all other mail. */
export const lookElsewhere = () =>
  batch(() => {
    if (picked().size) letGo();
    amongDeleted.update((on) => !on);
    lookAgain();
  });

/** Goes on with the arrow keys from the field: through what is offered there, and then through what was found. */
export function step(by: number) {
  if (inside()) return walk(by);
  const all = offered();
  const [first] = stops();
  const at = Math.min(reached(), all.length);
  if (first && (!all.length || (at === all.length && place() + by >= 0))) {
    reached.set(Infinity);
    return move(by);
  }
  const to = Math.max(-1, Math.min(at + by, first ? all.length : all.length - 1));
  if (to === all.length) {
    reached.set(Infinity);
    return open(first, { typing: true });
  }
  reached.set(to);
  if (all[to]) announce(aloud(all[to].label, all[to].aside));
}

/** Goes to the next place in the open letter, and after the last one to the first. */
function walk(by: number) {
  const count = matches().length;
  if (count) goTo(matches()[(Math.max(reached(), by < 0 ? 0 : -1) + by + count) % count]);
}
export const goTo = (match: Match) =>
  batch(() => {
    // Whoever looks through the letter has turned to it.
    attend(MAIN);
    turned.update((n) => n + 1);
    reached.set(matches().indexOf(match));
    went.update((n) => n + 1);
    announce(around(match).join(""));
  });

/** Takes what the arrow keys are at, or opens what was found first. */
export async function enter() {
  if (inside()) return walk(1);
  const offer = offered()[reached()];
  if (offer) return take(offer);
  // Whoever types fast may be done before it was found.
  await seeking;
  const row = stops()[Math.max(0, place())];
  if (row) open(row);
}

/** Goes on to the next letter in the list, or place in the open one. */
export function move(by: number) {
  if (inside()) return walk(by);
  const all = stops();
  const at = place();
  const row = all[Math.max(0, Math.min(all.length - 1, at + by))];
  if (row && all.indexOf(row) !== at) open(row, { typing: true });
}

/**
 * Remembers how the letters lie before some are dealt with, for the next one to be open afterwards: the one after them
 * that stays, or the one before them at the end. What was open besides them stays open.
 */
export function goingOn() {
  const all = stops();
  // Whoever picks some from the list of a phone stays there.
  const at = small() && picked().size ? -1 : place();
  const held = picked().size ? [...picked()] : [selected() ?? ""];
  return (gone: Set<string>, seen = PASSED) => {
    if (!held.some((id) => gone.has(id))) return;
    // More may have left the list with them, as all else does that a blocked sender wrote.
    const stays = (row: Stop) => !gone.has(row.id) && !gone.has(opens(row)) && inList(opens(row));
    const next = at < 0 ? undefined : (all.slice(at).find(stays) ?? all.slice(0, at).findLast(stays));
    if (next) return open(next, { seen });
    select(null);
    openFirst();
  };
}

/** The same for what the user deals with. Whoever looked through the open letter is back where that lies, if it goes. */
function dealing(them?: Thread[]) {
  if (inside() && (!them || them.some(({ id }) => id === selected()))) search(null);
  return goingOn();
}

/** The ways back from what was done, newest last. */
const back: (() => void)[] = [];

const forget = (way: () => void) => back.includes(way) && back.splice(back.indexOf(way), 1);

/** Says what was done, with the way back: from the toast, or by key while it is the latest. */
export function offer(said: string | (() => string), takeBack: () => void, how: { lasts?: number } = {}) {
  let hide = () => {};
  const way = () => {
    if (!forget(way)) return;
    clearTimeout(told);
    hide();
    takeBack();
  };
  back.push(way);
  // The word goes with it: a button that is still there has to work.
  if (how.lasts) setTimeout(() => forget(way) && hide(), how.lasts);
  const told = onceThere(() => (hide = toast(said, { label: t("undo"), run: way }, how.lasts ?? 10_000)));
}

/** Says something once what leaves has come to where it goes. */
export const onceThere = (say: () => void) =>
  setTimeout(say, Math.max(0, ...leaving().map((one) => FLIGHT - goesAt(one))));

/** Takes back the latest thing the user did. */
export const undo = () => back.at(-1)?.();
export const undoable = () => back.length > 0;

/** Does something and shows what became of it; a refusal is said in the engine's words. Gives whether all of it was done. */
export function attempt(work: () => Outcome | unknown, said?: string) {
  try {
    const outcome = work() as Outcome | null;
    load();
    const left = outcome?.items?.some((item) => item.error);
    if (left) complain(t("said.changed"));
    else if (outcome?.batch && said) {
      const { batch: id } = outcome;
      offer(said, () => revert([id]));
    }
    return !left;
  } catch (error) {
    complain((error as Error).message);
    return false;
  }
}

/** Changes a setting. */
export const set = (what: Partial<Settings>) => attempt(() => engine.setSettings(what));

/** What was open before some letters were dealt with, and where those are put, unless they stay in the list on show. */
type Before = {
  to: Page | null;
  open: string | undefined;
  out: boolean;
  apart: { id: string; at: string; out: boolean }[];
};
const remember = (to: Page): Before => ({
  to: remains(to) ? null : to,
  open: conversation()?.thread.id,
  out: pulled(),
  apart: apart().map(({ open, pulled }) => ({ id: open()!.thread.id, at: open()!.main.id, out: pulled() })),
});

/** Takes back logged changes, or all of what a command did. What was in hand is there again. */
export function revert(ids: string[], before?: Before) {
  batch(() => {
    let back: string[] = [];
    attempt(() => {
      const items = ids.flatMap((id) => engine.undo(id).items);
      back = items.map(({ id }) => id);
      return { batch: null, items };
    });
    leaving.set([]);
    glide(0);
    if (!before) return;
    for (const { id, ...how } of before.apart) if (back.includes(id) && spotOf(id) === MAIN) openApart(id, how);
    if (!before.to) return;
    flyBack(back, before.to);
    // On another page than where that was it is only put back.
    if (inList(before.open) && back.includes(before.open!)) select(before.open!, { out: before.out });
  });
}

/**
 * In the update that follows, what moves glides to its new place, and what comes or goes fades. What comes out from under
 * paper is there at once: `appear` is 0 then.
 */
export const glide = (appear = 220) =>
  LayoutAnimation.configureNext({
    duration: 220,
    create: appear ? { type: "easeOut", property: "opacity", duration: appear } : undefined,
    update: { type: "easeOut" },
    delete: { type: "easeOut", property: "opacity", duration: 140 },
  });

/** Whether a thread is from someone who waits to be let in. */
export const strange = ({ place }: Thread) => place === "screener";

/** Whether a thread was caught as spam, so that it may not be from whom it says. */
export const caught = ({ place }: Thread) => place === "spam";

/** Whether a thread is out of the way, so that what is left to do is to bring it back. */
export const filed = ({ place }: Thread) => place !== "inbox" && place !== "later";

/** Whether the user wrote last, and to somebody who may answer: machines do not. */
export const awaits = ({ kind, senders }: Thread) => kind === "person" && senders.at(-1) === "";

/** Whether threads can be put off. Those that are out of the way can if an answer is still to come. */
export const defers = (them: Thread[]) =>
  !them.every(filed) || them.every((one) => one.place === "done" && awaits(one));

/** Whether a thread is one to keep, which can be pinned or put into a folder. */
export const keeps = ({ place }: Thread) => ["inbox", "later", "done"].includes(place);

/**
 * What an action works on unless it is told: the threads that were picked, or the open one. In Drafts it is none: there
 * one deals with what was not sent yet, and not with the letter that it answers.
 */
export function inHand(at = MAIN) {
  if (at === MAIN && (picked().size || choosing())) return picks();
  return at.open() && !(at === MAIN && amongDrafts()) ? [at.open()!.thread] : [];
}

/** How long a letter takes to where it is put, and how much of that it lies there for its mark to come down. */
export const FLIGHT = 560;
export const LYING = 240;
/** The moment of that at which something begins: what gets no mark goes at once. */
export const goesAt = ({ to, paid }: Leaving) => (to === "done" || paid ? 0 : LYING);

/** Where something goes that is dealt with: to a page, or out of the window, as what is sent, or thrown away. */
export type Where = Page | "away" | "gone";
/**
 * What was dealt with a moment ago, on its way there: a conversation, or a letter that goes out, as it was read or as
 * it was written, which may lie beside one.
 */
export type Leaving = {
  id: string;
  to: Where;
  open?: Open;
  draft?: Draft;
  letter?: Letter;
  /** Whether it goes out, and gets its stamp for that. */
  paid?: boolean;
  /** The blue sheet under a letter that it is written on, by the name that has on the desk. */
  sheet?: string;
  /** One of several that were picked. */
  thread?: Thread;
};
export const leaving = signal<Leaving[]>([]);
export function fly(...them: Leaving[]) {
  leaving.update((all) => [...all, ...them].slice(-SPREAD));
  // Where nobody sees it, as with no window open, it is there all the same.
  setTimeout(() => leaving().some((one) => them.includes(one)) && landed(...them), 2 * FLIGHT);
}

/** What the user has before them, the open letter or those they picked, for those of it to fly there that are dealt with. */
function inSight(to: Page): Leaving[] {
  const open = conversation();
  if (open) return [{ id: open.thread.id, to, open }];
  return small() ? [] : spread().map((thread) => ({ id: thread.id, to, thread }));
}
/** What was taken back, on its way from where it was put, over what is open meanwhile. */
export const returning = signal<{ ids: string[]; from: Where; over: Open | null } | null>(null);
export function flyBack(ids: string[], from: Where) {
  const back = { ids, from, over: conversation() };
  returning.set(back);
  // What lies nowhere but in the list has no way to go.
  setTimeout(() => returning() === back && returned(), FLIGHT);
}
export function returned() {
  glide(0);
  returning.set(null);
}
/** Whether something is on its way there or back. What is said about a page changes once it has come to it. */
export const onTheWay = computed(() => leaving().length > 0 || returning() !== null);
/** How many letters are new, as the page is told to have them. */
export const news = computed<number>((before) => (before !== undefined && onTheWay() ? before : counts().unread));
/** The page something came to last, heard every time. */
export const landing = signal<Where | null>(null, { equals: false });
export function landed(...them: Leaving[]) {
  batch(() => {
    leaving.update((all) => all.filter((one) => !them.includes(one)));
    landing.set(them[0].to);
  });
}

/** Whether what is put there stays in the list on show, as what the user sent does wherever it waits. */
export const remains = (to: Page) => outgoing() && to !== "trash" && to !== "spam";

/** Moves threads somewhere else, and goes on to the next one if they were open. Gives the batch that takes it back. */
export function put(change: Move | Filing, them = inHand(), to = change.to as Page) {
  if (!them.length) return null;
  const goOn = dealing(them);
  const seen = inSight(to);
  let made: string | null = null;
  glide(0);
  batch(() => {
    const work = () => {
      const outcome = engine.act(change, them);
      made = outcome.batch;
      return outcome;
    };
    if (!attempt(work)) return;
    const gone = new Set(them.map(({ id }) => id));
    shut(({ open }) => gone.has(open()!.thread.id));
    if (remains(to)) return;
    fly(...seen.filter(({ id }) => gone.has(id)));
    goOn(gone);
  });
  return made;
}

/** The same, and says so. Gives whether it was done. */
function file(change: Move | Filing, said: (name: string) => string, them = inHand(), to = change.to as Page) {
  // Nobody puts away what they have not seen: what came meanwhile is shown first.
  if (them.length === 1 && showing(them[0].id).filter(catchUp).length) {
    toast(spaced(t("said.another", { name: face(them[0]) })));
    return false;
  }
  const was = remember(to);
  const made = put(change, them, to);
  if (!made) return false;
  const folder = "folder" in change ? change.folder : "";
  const text = them.length > 1 ? t(`did.${change.to}`, { count: them.length, folder }) : spaced(said(face(them[0])));
  offer(text, () => revert([made], was));
  return true;
}

export function finish(them = inHand()) {
  const unsent = them.length === 1 && waiting().some(({ threadId }) => threadId === them[0].id);
  // Once, on mail that is somewhere else as well.
  const first = mailbox() === "own" && !heardOfDone();
  const said = first ? "said.done.first" : unsent ? "said.done.unsent" : "said.done";
  if (file({ to: "done" }, (name) => t(said, { name }), them) && first) setHeardOfDone(true);
}
export const toInbox = (them?: Thread[]) => file({ to: "inbox" }, (name) => t("said.inbox", { name }), them);
export const trash = (them?: Thread[]) => file({ to: "trash" }, (name) => t("said.trash", { name }), them);
export const spam = (them?: Thread[]) => file({ to: "spam" }, (name) => t("said.spam", { name }), them);
/** Puts threads off until a time, or until somebody writes back. */
export const later = (until: number | null, them = inHand()) => {
  const said = them.every(awaits) ? "remind.back" : "said.later";
  const words = (name: string) =>
    until ? t(said, { name, time: moment(until, true) }) : t("later.answer.said", { name });
  return file({ to: "later", until }, words, them);
};

/** The folders that threads can be put into: those of their account, or that all of their accounts have. */
export function foldersFor(them = inHand()) {
  const [first, ...others] = [...new Set(them.map(({ accountId }) => accountId))].map((id) => accountOf(id)?.folders);
  return (first ?? []).filter((name) => others.every((folders) => folders?.includes(name))).sort(byName);
}

/**
 * Puts threads into one of the user's folders or a `fresh` one, and out of the inbox; or takes them out of it, if all of
 * them are in it.
 */
export function toFolder(name: string, them = inHand(), fresh = false) {
  if (!them.length) return;
  const to = !fresh && them.every(({ folders }) => folders.includes(name)) ? "unfile" : "file";
  const change: Filing = to === "file" ? { to, folder: name, new: fresh } : { to, folder: name };
  const said = (who: string) => t(`said.${to}`, { name: who, folder: name });
  // What was dealt with stays where one looks, unless that is the folder it is taken out of, for another one or none.
  const labels = them.every(({ accountId }) => accountOf(accountId)?.labels);
  const leaves = page() === "folder" ? !labels : !them.every(({ place }) => place === "done");
  const goes = to === "unfile" ? folder() === name : leaves;
  if (goes) file(change, said, them, to === "file" ? "folder" : "done");
  else attempt(() => engine.act(change, them), spaced(said(face(them[0]))));
}

const marks = { read: "read", unread: "unread", pin: "pinned", unpin: "unpinned" } as const;
/** Changes threads where they are. That is seen on them, so there is a way back, but no word about it except aloud. */
function mark(to: keyof typeof marks, them: Thread[], before = () => {}) {
  let made: Outcome | undefined;
  before();
  if (!them.length || !attempt(() => (made = engine.act({ to }, them))) || !made?.batch) return;
  const { batch: id } = made;
  announce(t(marks[to]));
  const way = () => {
    forget(way);
    before();
    revert([id]);
  };
  back.push(way);
}

/** What was just pinned, or is not any more, until the others have made room for its words where it is now. */
export const moving = signal<string[]>([]);
function makeRoom(ids: string[]) {
  if (!home()) return;
  moving.set(ids);
  setTimeout(() => moving.set([]), 90);
}
export function togglePin(all = inHand()) {
  const them = all.filter(keeps);
  glide();
  mark(them.every((one) => one.pinned) ? "unpin" : "pin", them, () => makeRoom(them.map(({ id }) => id)));
}
/** What is muted goes to Done, with whatever else is written in it, until it is wanted back. */
export function toggleMute(them = inHand()) {
  if (!them.length) return;
  const to = them.every((one) => one.muted) ? "unmute" : "mute";
  const said = () => t(`said.${to}`);
  const goes = them.every(({ place }) => (place === "done") === (to === "unmute"));
  if (goes) file({ to }, said, them, to === "mute" ? "done" : "inbox");
  else attempt(() => engine.act({ to }, them), said());
}
export function toggleRead(them = inHand()) {
  for (const { reading } of them.flatMap(({ id }) => showing(id))) clearTimeout(reading);
  mark(them.some((one) => one.unread) ? "read" : "unread", them);
}

/** Clears a part of the inbox at once, as much of it as it was said to have. */
export function sweep(what: Sweep) {
  const seen = inSight("done");
  const was = remember("done");
  const goOn = dealing();
  let made: Outcome | undefined;
  glide(0);
  const done = batch(() => {
    if (!attempt(() => (made = engine.sweep(what, account(), look)))) return false;
    const gone = new Set(made!.items.map(({ id }) => id));
    fly(...seen.filter(({ id }) => gone.has(id)));
    goOn(gone);
    return true;
  });
  const { batch: id, items } = made ?? {};
  if (done && id) offer(t("said.swept", { count: items!.length }), () => revert([id], was));
}

/** Spam or Deleted, if that is the page on show and there is anything in it. */
export const clears = computed(() => {
  const at = page();
  return (at === "spam" || at === "trash") && query() === null && (threads().length || beyond()) ? at : null;
});

/** Deletes all of that for good, once the user has said that they mean it. What comes in meanwhile stays. */
export async function clear() {
  const at = clears();
  if (!at) return;
  const [of, there] = [account(), engine.thrown(at, account())];
  const from = and(inView().map(({ label }) => label));
  const sure = confirm(t("clear.title", { page: pageName() }), t("clear.note", { from }), t("clear.yes"));
  if (!(await sure)) return;
  glide(0);
  attempt(() => engine.empty(at, of, there));
}

/** Decides about whoever wrote these letters, or about `everybody` at a domain. */
function decide(change: "welcome" | "block", them = inHand(), everybody?: string) {
  if (!them.length) return;
  const addresses = everybody ? [everybody] : [...new Set(them.map((thread) => thread.address))];
  // Who is let in may be answered now, so their letter stays open.
  const stays = change === "welcome" && them.length === 1 && selected() === them[0].id;
  const goOn = dealing(them);
  const to = change === "welcome" ? "inbox" : "spam";
  const seen = inSight(to);
  const was = stays ? undefined : remember(to);
  const made: string[] = [];
  glide(stays ? undefined : 0);
  const done = batch(() => {
    const work = () => {
      for (const address of addresses) {
        const { batch } = engine[change](address);
        if (batch) made.push(batch);
      }
    };
    if (!attempt(work)) return false;
    // Letters that others wrote in as well are still where they were.
    const gone = stays ? [] : them.flatMap(({ id }) => (engine.thread(id).thread.place === to ? [id] : []));
    if (gone.length) {
      // Who is let in may be answered there, too.
      if (change === "block") shut(({ open }) => gone.includes(open()!.thread.id));
      fly(...seen.filter(({ id }) => gone.includes(id)));
      goOn(new Set(gone));
    }
    return true;
  });
  if (!done || !made.length) return;
  const count = addresses.length;
  const name = everybody ? nameOf({ name: "", address: everybody }) : face(them[0]);
  const said = count > 1 ? t(`did.${change}`, { count }) : spaced(t(`said.${change}`, { name }));
  offer(said, () => revert(made, was));
}
export const welcome = (them?: Thread[], everybody?: string) => decide("welcome", them, everybody);
export const block = (them?: Thread[], everybody?: string) => decide("block", them, everybody);

/** The domain that a letter is from, if everybody there can still be blocked. */
export function blockable(thread: Thread) {
  const company = fromOthers(thread) ? engine.company(thread.address) : null;
  return company && !company.blocked ? company.domain : null;
}

/** Whether a thread lies among what people write, as what the post brings back does. */
export const byHand = ({ kind }: Thread) => kind === "person" || kind === "returned";

/** Says that a sender is a person after all, or a machine. Their mail lies where it belongs then, now and from here on. */
export function sort(one: Thread) {
  const to = byHand(one) ? "notice" : "person";
  attempt(() => engine.sort(one.address, to), t(`said.sort.${to}`));
}

/** Has what somebody writes come before all other mail, or lie among it again: also what is here. */
export function prioritize(address: string, first = true) {
  const name = nameOf(engine.contact(address) ?? { name: "", address });
  const said = spaced(t(first ? "said.prioritize" : "said.deprioritize", { name }));
  const theirs = () => rows().flatMap((row) => ("thread" in row && row.thread.priority === address ? [row.id] : []));
  const before = theirs();
  glide();
  batch(() => {
    attempt(() => engine[first ? "prioritize" : "deprioritize"](address), said);
    makeRoom([...before, ...theirs()]);
  });
}

/** Removes an account and its mail. Without any, the app greets as on its first day, unless a server looks after it. */
export async function removeAccount(id: string) {
  if (account() === id) account.set(null);
  try {
    await meanwhile(t("said.removing"), engine.removeAccount(id));
  } catch (error) {
    return complain((error as Error).message);
  }
  load();
  if (!accounts().length && !following()) settled(engine.closeSample().mailbox);
}

const happened: ((event: Happened) => void)[] = [];
/** Hears what the engine says beside "something changed". */
export const onHappened = (heard: (event: Happened) => void) => void happened.push(heard);
export const happen = (event: Happened) => happened.forEach((heard) => heard(event));

/** Whether the letter that greets the user lies on the desk. */
export const greeting = signal(false);

/** Shows the mailbox that is open now. */
export function settled(open: Mailbox["mailbox"]) {
  if (!open) greeting.set(true);
  else if (greeting()) {
    LayoutAnimation.configureNext({ duration: 180, delete: { type: "easeOut", property: "opacity" } });
    setTimeout(() => greeting.set(false), 400);
  }
  // What was looked for in one mailbox is nothing to the next one.
  if (mailbox() && mailbox() !== open) forgetSearches();
  batch(() => {
    shut(() => true);
    mailbox.set(open);
    account.set(null);
    if (!open) {
      following.set(null);
      accounts.set([]);
      signatures.set([]);
      fetching.set({});
      unread.set(0);
    }
    go("inbox");
  });
}

/** Whether the mailbox is about to be closed, or moves to a server. Nothing can be done with it until that is over. */
export const closing = signal(false);

/** Shows what there is once the mailbox is closed, or the same one if that does not work. */
export async function closed(work: Promise<Mailbox>) {
  closing.set(true);
  try {
    const open = await work;
    // How far it was with its accounts is nothing to the next one.
    fetching.set({});
    settled(open.mailbox);
    return open;
  } finally {
    closing.set(false);
    load();
  }
}

export function start() {
  listen((event) => {
    // What is still heard of a mailbox that is closed, or about to be, comes too late.
    if ((closing() && event.type !== "moving") || !mailbox()) return;
    if (event.type === "changed") load();
    else if (event.type === "progress") {
      const { [event.accountId]: _, ...others } = fetching();
      const { done, total } = event;
      fetching.set(done < total ? { ...others, [event.accountId]: { done, total } } : others);
    } else if (event.type === "refused") complain(t("said.refused", { why: event.why }));
    else if (event.type === "folderRefused")
      complain(t("said.folder.refused", { folder: event.folder, why: explain(event.error) }));
    else happen(event);
  });
  settled(engine.open().mailbox);
  // What waits for a network goes on once there is one, and not only when it is its turn again.
  let online = true;
  effect(() => {
    const back = network().online && !online;
    online = network().online;
    if (back && untracked(mailbox)) engine.refresh();
  });
}

/** Opens the sample. The letter that greeted the user is in it, among those that are dealt with. */
export function lookAround() {
  const letter = (["greeting", "text", "closing", "signature"] as const)
    .map((part) => t(`letter.${part}`))
    .join("\n\n");
  settled(engine.openSample(chinese(), t("letter.subject"), letter).mailbox);
}
