// The mail as the app shows it: what is on screen, and everything that can be
// done to it. Buttons, menus, keys and the palette all call the functions here.
import { batch, computed, LayoutAnimation, signal } from "nsh";
import { locale } from "nsh";
import { t } from "nsh/i18n";
import { complain, toast } from "../ui/Toast";
import {
  type Account,
  type Activity,
  type Agent,
  type Change,
  type Conversation,
  type Counts,
  type Draft,
  engine,
  type Happened,
  listen,
  type Mailbox,
  type Outcome,
  type Settings,
  type Thread,
  type View,
} from "./native";
import { clock, day, daysAgo, month, when } from "./text";

export type Page = View | "drafts" | "activity";

/** A thread in the list, and its time as this page tells it. */
type Listed = { id: string; thread: Thread; at: string };

/** What the list shows, top to bottom. */
export type Row =
  | ({ type: "thread" } & Listed)
  | ({ type: "machine" } & Listed)
  | { type: "draft"; id: string; draft: Draft }
  | { type: "fold"; id: typeof FOLD; threads: Thread[] }
  | { type: "label"; id: string; text: string };

export const FOLD = "machines";
const PAGE = 100;
/** People's letters fill the inbox at once, so that what machines sent has its place right under them. */
const PEOPLE = 1000;

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const stored = <T>(value: T) => signal<T>(value, { equals: same });

/** Keeps the old object of whatever did not change, so its row is left alone. */
function keep<T extends { id: string }>(old: readonly T[], next: T[]) {
  const known = new Map(old.map((item) => [item.id, item]));
  return next.map((item) => {
    const was = known.get(item.id);
    return was && same(was, item) ? was : item;
  });
}

export const mailbox = signal<Mailbox["mailbox"]>(null);
export const page = signal<Page>("inbox");
/** The one account shown, or all of them. */
export const account = signal<string | null>(null);
/** What the user searches for; `null` while they do not. */
export const query = signal<string | null>(null);
export const machinesOpen = signal(false);

export const accounts = stored<Account[]>([]);
export const agents = stored<Agent[]>([]);
/** What agents did, newest first; read while its page is open. */
export const activity = signal<Activity[]>([]);
export const settings = stored<Settings>({
  agents: true,
  agentLevel: "draft",
  undoSendSeconds: 10,
  screener: true,
  remoteImages: false,
});
export const counts = stored<Counts>({
  inbox: 0,
  machines: 0,
  old: 0,
  unread: 0,
  later: 0,
  screener: 0,
  drafts: 0,
  waiting: 0,
  outbox: 0,
});
/** Letters from people that were not read yet, in all accounts, whichever one is shown. */
export const unread = signal(0);
/** How far the first look at each new account is. */
export const fetching = signal<Record<string, { done: number; total: number }>>({});
const threads = signal<Thread[]>([]);
/** What machines sent to the inbox, newest first; the other threads there are from people. */
const machines = signal<Thread[]>([]);
export const drafts = signal<Draft[]>([]);
/** Drafts that were just thrown away, and may be wanted back. */
export const thrown = new Set<string>();
const limit = signal(PAGE);

export const selected = signal<string | null>(null);
/** The draft to bring into view in the open conversation; heard every time it is set. */
export const sought = signal<string | null>(null, { equals: false });
export const conversation = stored<Conversation | null>(null);

export const accountOf = (id: string) => accounts().find((a) => a.id === id);
/** Drafts agents wrote that wait for the user's word. */
export const waiting = computed(() => drafts().filter((d) => d.state === "waiting"));
/** The others: letters the user left unfinished or that leave later. */
export const unfinished = computed(() =>
  drafts().filter((d) => d.state !== "waiting" && (!account() || d.accountId === account())),
);

const isMachine = (thread: Thread) => thread.kind !== "person" && !thread.pinned;

/** Letters from people get a full row, the rest one line. */
const row = (thread: Thread): Row => ({
  type: isMachine(thread) ? "machine" : "thread",
  id: thread.id,
  thread,
  at: when(thread.date),
});

export const rows = computed<Row[]>(() => {
  if (query()) return threads().map(row);
  switch (page()) {
    case "drafts":
      return unfinished().map((draft) => ({ type: "draft", id: draft.id, draft }));
    case "inbox": {
      const out = threads().map(row);
      if (machines().length) out.push({ type: "fold", id: FOLD, threads: machines() });
      if (machinesOpen()) out.push(...machines().map(row));
      return out;
    }
    case "later":
      return dated(threads(), (thread) => thread.laterUntil);
    case "screener":
      return threads().map((thread) => ({ ...row(thread), type: "thread" }) as Row);
    default:
      return dated(threads(), (thread) => thread.date);
  }
});

/** Threads under the days they belong to, months once they are old. */
function dated(threads: Thread[], at: (thread: Thread) => number | null) {
  const out: Row[] = [];
  let last = "";
  for (const thread of threads) {
    const time = at(thread);
    const near = time !== null && Math.abs(daysAgo(time)) < 7;
    const label = time === null ? t("time.someday") : near ? day(time) : month(time);
    if (label !== last) out.push({ type: "label", id: `label ${label}`, text: label });
    last = label;
    out.push({ ...row(thread), at: near ? clock(time) : when(time ?? thread.date) } as Row);
  }
  return out;
}

/** Threads that match; `null` while the words cannot be read, such as `has:fil` on its way to `has:file`. */
export function lookUp(text: string, within: string | null, most?: number) {
  try {
    return engine.search(text, within, most);
  } catch {
    return null;
  }
}

/** Reads everything on screen again. The engine answers from its store, in a few milliseconds. */
export function load() {
  if (!mailbox()) return;
  batch(() => {
    const text = query()?.trim();
    const shown = page();
    accounts.set(engine.accounts());
    settings.set(engine.settings());
    agents.set(engine.agents());
    counts.set(engine.counts(account()));
    unread.set(account() ? engine.counts(null).unread : counts().unread);
    drafts.set(
      keep(
        drafts(),
        engine.drafts().filter((d) => !thrown.has(d.id)),
      ),
    );
    if (text) threads.set(keep(threads(), lookUp(text, account()) ?? threads()));
    else if (shown === "drafts") threads.set([]);
    else if (shown === "activity") {
      activity.set(keep(activity(), engine.activity(true)));
      threads.set([]);
    } else {
      const inbox = shown === "inbox";
      const list = { view: shown, account: account(), limit: limit() };
      const people = inbox ? { ...list, machines: false, limit: PEOPLE + limit() } : list;
      threads.set(keep(threads(), engine.threads(people)));
      machines.set(inbox ? keep(machines(), engine.threads({ ...list, machines: true })) : []);
    }
    read(selected());
  });
}

/** Loads the open conversation. */
function read(id: string | null) {
  if (!id || id === FOLD || id.startsWith("dft_")) return conversation.set(null);
  try {
    conversation.set(engine.thread(id));
  } catch {
    batch(() => {
      selected.set(null);
      conversation.set(null);
    });
  }
}

export function more() {
  const { inbox, machines: all } = counts();
  const left =
    page() === "inbox" && !query()
      ? threads().length < inbox - all || (machinesOpen() && machines().length < all)
      : threads().length >= limit();
  if (!left) return;
  limit.update((n) => n + PAGE);
  load();
}

let reading: ReturnType<typeof setTimeout> | undefined;

/** Opens a thread, at one of its drafts if that is what is sought, and marks it read once it had a moment to be seen. */
export function select(id: string | null, draft: string | null = null) {
  batch(() => {
    selected.set(id);
    read(id);
    sought.set(draft);
  });
  clearTimeout(reading);
  if (conversation()?.thread.unread) {
    reading = setTimeout(() => attempt(() => engine.act({ to: "read" }, [id!])), 700);
  }
}

export function go(to: Page) {
  batch(() => {
    page.set(to);
    query.set(null);
    limit.set(PAGE);
    selected.set(null);
    load();
  });
}

/** Opens a thread on the page it is on. */
export function reveal(id: string) {
  const { thread } = engine.thread(id);
  batch(() => {
    go(thread.place);
    select(id);
  });
}

export function onlyAccount(id: string | null) {
  batch(() => {
    account.set(account() === id ? null : id);
    limit.set(PAGE);
    load();
  });
}

export function search(text: string | null) {
  batch(() => {
    query.set(text);
    selected.set(null);
    load();
  });
}

const stops = () => rows().filter((row) => row.type !== "label");

export function move(by: number) {
  const all = stops();
  if (!all.length) return;
  const at = all.findIndex((row) => row.id === selected());
  select(all[at < 0 ? 0 : Math.max(0, Math.min(all.length - 1, at + by))].id);
}

/** Where the eye goes when a row leaves: the one after it, or before it at the end. */
function neighbour(id: string) {
  const all = stops();
  const at = all.findIndex((row) => row.id === id);
  const next = all[at + 1] ?? all[at - 1];
  return at < 0 || !next || next.type === "fold" ? null : next.id;
}

/** The ways back from what was done, newest last. */
const back: (() => void)[] = [];

const forget = (way: () => void) => back.includes(way) && back.splice(back.indexOf(way), 1);

/** Says what was done, with the way back: from the toast, or by key while it is the latest. */
export function offer(said: string, takeBack: () => void, lasts?: number) {
  const way = () => {
    if (!forget(way)) return;
    hide();
    takeBack();
  };
  back.push(way);
  if (lasts) setTimeout(() => forget(way), lasts);
  const hide = toast(said, { label: t("undo"), run: way }, lasts);
}

/** Takes back the latest thing the user did. */
export const undo = () => back.at(-1)?.();

/** Does something and shows what became of it; a refusal is said in the engine's words. */
function attempt(work: () => Outcome | unknown, said?: string) {
  try {
    const outcome = work() as Outcome | null;
    load();
    const failed = outcome?.items?.find((item) => item.error);
    if (failed) complain(failed.error!);
    else if (outcome?.batch && said) {
      const { batch: id } = outcome;
      offer(said, () => revert(id));
    }
    return true;
  } catch (error) {
    complain((error as Error).message);
    return false;
  }
}
export { attempt };

/** Takes back a logged change, or all of what one command did. */
export function revert(id: string) {
  settle();
  let restored: string | undefined;
  attempt(() => {
    const outcome = engine.undo(id);
    if (outcome.items.length === 1) restored = outcome.items[0].id;
    return outcome;
  });
  if (restored && rows().some((row) => row.id === restored)) select(restored);
}

/** Rows glide to their new places in the update that follows. */
const settle = () =>
  LayoutAnimation.configureNext({
    duration: 220,
    create: { type: "easeOut", property: "opacity" },
    update: { type: "easeOut" },
    delete: { type: "easeOut", property: "opacity", duration: 140 },
  });

/** What an action works on: the thread it names, or the one that is open. */
const target = (id?: string) => id ?? conversation()?.thread.id;

/** Moves a thread somewhere else and goes on to the next one. Gives the batch that takes it back. */
export function put(change: Change, id = target()) {
  if (!id) return null;
  const next = id === selected() ? neighbour(id) : selected();
  let made: string | null = null;
  settle();
  batch(() => {
    const work = () => {
      const outcome = engine.act(change, [id]);
      made = outcome.batch;
      return outcome;
    };
    if (attempt(work) && id !== next) select(next);
  });
  return made;
}

function file(change: Change, said: string, id?: string) {
  const made = put(change, id);
  if (made) offer(said, () => revert(made));
}

export const finish = (id?: string) => file({ to: "done" }, t("said.done"), id);
export const toInbox = (id?: string) => file({ to: "inbox" }, t("said.inbox"), id);
export const trash = (id?: string) => file({ to: "trash" }, t("said.trash"), id);
export const spam = (id?: string) => file({ to: "spam" }, t("said.spam"), id);
export const later = (until: number | null, id?: string) =>
  file({ to: "later", until }, until ? t("said.later", { day: day(until) }) : t("said.someday"), id);

/** Changes a thread where it is. */
function mark(change: Change, id = target()) {
  if (id) attempt(() => engine.act(change, [id]));
}

const find = (id = target()) =>
  conversation()?.thread.id === id
    ? conversation()!.thread
    : [...threads(), ...machines()].find((thread) => thread.id === id);

export const togglePin = (id?: string) => mark({ to: find(id)?.pinned ? "unpin" : "pin" }, id);
export const toggleMute = (id?: string) => mark({ to: find(id)?.muted ? "unmute" : "mute" }, id);
export function toggleRead(id?: string) {
  clearTimeout(reading);
  mark({ to: find(id)?.unread ? "read" : "unread" }, id);
}

/** Clears a part of the inbox at once: what machines sent, or what is older than two weeks. Pinned threads stay. */
export function sweep(what: "machines" | "old") {
  const count = counts()[what];
  if (!count) return;
  settle();
  if (!attempt(() => engine.sweep(what, account()), t(`said.${what}`, { count }))) return;
  if (what === "machines") machinesOpen.set(false);
  if (page() === "inbox" && conversation()?.thread.place !== "inbox") select(null);
}

export const toggleMachines = () => {
  settle();
  machinesOpen.update((open) => !open);
};

function decide(change: "welcome" | "block", id?: string) {
  const thread = find(id);
  if (!thread) return;
  const next = neighbour(thread.id);
  settle();
  const said = t(change === "welcome" ? "said.welcome" : "said.block", { name: thread.senders[0] || thread.address });
  if (attempt(() => engine[change](thread.address), said)) select(next);
}
export const welcome = (id?: string) => decide("welcome", id);
export const block = (id?: string) => decide("block", id);

/** Removes an account and its mail from this machine. Without any, the app greets as on its first day. */
export function removeAccount(id: string) {
  if (account() === id) account.set(null);
  if (attempt(() => engine.removeAccount(id)) && !accounts().length) settled(engine.closeSample().mailbox);
}

const happened: ((event: Happened) => void)[] = [];
/** Hears what the engine says beside "something changed". */
export const onHappened = (heard: (event: Happened) => void) => void happened.push(heard);

/** Shows the mailbox that is open now. */
export function settled(open: Mailbox["mailbox"]) {
  batch(() => {
    mailbox.set(open);
    account.set(null);
    go("inbox");
  });
}

export function start() {
  listen((event) => {
    if (event.type === "changed") load();
    else if (event.type === "progress") {
      const { [event.accountId]: _, ...others } = fetching();
      const { done, total } = event;
      fetching.set(done < total ? { ...others, [event.accountId]: { done, total } } : others);
    } else for (const heard of happened) heard(event);
  });
  settled(engine.open().mailbox);
}

export const lookAround = () => settled(engine.openSample(locale().startsWith("zh")).mailbox);
