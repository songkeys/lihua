// The mail as the app shows it: what is on screen, and everything that can be
// done to it. Buttons, menus, keys and the palette all call the functions here.
import { batch, computed, LayoutAnimation, signal } from "nsh";
import { locale } from "nsh";
import { t } from "nsh/i18n";
import { complain, meanwhile, toast } from "../ui/Toast";
import {
  type Account,
  type Activity,
  type Agent,
  type Change,
  type Conversation,
  type Counts,
  type Draft,
  engine,
  type Following,
  type Happened,
  listen,
  type Mailbox,
  type Outcome,
  type Seen,
  type Settings,
  type Thread,
  type View,
} from "./native";
import { clock, day, daysAgo, moment, month, spaced, when } from "./text";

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
/** The server that looks after this mail, if it is not this computer itself. */
export const following = stored<Following | null>(null);
/** Whether that cannot be heard now, so that what is here may be old. */
export const cutOff = computed(() => Boolean(following()?.trouble));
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
export const thrown = new Map<string, Seen>();
const limit = signal(PAGE);

export const selected = signal<string | null>(null);
const none: ReadonlySet<string> = new Set();
/** Threads picked to be dealt with at once: several, or none. */
const picked = signal(none);
/** The draft to bring into view in the open conversation; heard every time it is set. */
export const sought = signal<string | null>(null, { equals: false });
export const conversation = stored<Conversation | null>(null);

export const accountOf = (id: string) => accounts().find((a) => a.id === id);
/** How far back all mail is here in what is shown, as long as older letters are still to come. */
export const reaches = computed(() => {
  const shown = accounts().filter(({ id }) => !account() || id === account());
  return shown.reduce<number | null>((last, { reaches: at }) => (at === null ? last : Math.max(at, last ?? at)), null);
});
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

/** The threads that were picked, in the order of the list. */
export const picks = computed<Thread[]>(() =>
  picked().size ? rows().flatMap((row) => ("thread" in row && picked().has(row.id) ? [row.thread] : [])) : [],
);

/** Whether a row is the open one, or among those that were picked. */
export const isOn = (id: string) => (picked().size ? picked().has(id) : selected() === id);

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
    following.set(engine.following());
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
  if (asked) answered(asked);
}

/** The accounts as they were when the user asked for new mail, and what takes the word about it away. */
let asked: { before: Account[]; hide: () => void } | null = null;

/** The accounts that are not in trouble. The others have their own word in the sidebar. */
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

/** Loads the open conversation. */
function read(id: string | null) {
  if (!id || id === FOLD || picked().size || drafts().some((draft) => draft.id === id)) return conversation.set(null);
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

/** Opens a thread, at one of its drafts if that is what is sought, or a draft by itself. A thread is marked read once it had a moment to be seen. */
export function select(id: string | null, draft: string | null = null) {
  anchor = null;
  batch(() => {
    picked.set(none);
    selected.set(id);
    read(id);
    sought.set(draft);
  });
  clearTimeout(reading);
  const open = conversation()?.thread;
  if (open?.unread) reading = setTimeout(() => attempt(() => engine.act({ to: "read" }, [open])), 700);
}

/** Where a range of picked threads began. */
let anchor: string | null = null;

const threadIds = () => rows().flatMap((row) => ("thread" in row ? [row.id] : []));

/** Takes several threads in hand; one alone is simply opened. */
function pick(ids: string[], last: string | null) {
  if (ids.length < 2) return select(ids[0] ?? null);
  clearTimeout(reading);
  batch(() => {
    picked.set(new Set(ids));
    selected.set(last);
    conversation.set(null);
  });
}

/** Picks a thread beside what is open or picked already, or puts it back. */
export function pickAlso(id: string) {
  const ids = new Set(picked().size ? picked() : threadIds().filter((other) => other === selected()));
  if (!ids.delete(id)) ids.add(id);
  pick([...ids], id);
  anchor = id;
}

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
  const next = all[all.indexOf(selected() ?? "") + by];
  if (next) pickTo(next);
}

export const pickAll = () => pick(threadIds(), selected());

export function go(to: Page) {
  batch(() => {
    page.set(to);
    query.set(null);
    limit.set(PAGE);
    select(null);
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
    if (picked().size) select(null);
    load();
  });
}

export function search(text: string | null) {
  batch(() => {
    query.set(text);
    select(null);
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

/** Does something and shows what became of it; a refusal is said in the engine's words. Gives whether all of it was done. */
function attempt(work: () => Outcome | unknown, said?: string) {
  try {
    const outcome = work() as Outcome | null;
    load();
    const left = outcome?.items?.some((item) => item.error);
    if (left) complain(t("said.changed"));
    else if (outcome?.batch && said) {
      const { batch: id } = outcome;
      offer(said, () => revert(id));
    }
    return !left;
  } catch (error) {
    complain((error as Error).message);
    return false;
  }
}
export { attempt };

/** Takes back a logged change, or all of what one command did. */
export function revert(id: string) {
  glide();
  let restored: string | undefined;
  attempt(() => {
    const outcome = engine.undo(id);
    if (outcome.items.length === 1) restored = outcome.items[0].id;
    return outcome;
  });
  if (restored && rows().some((row) => row.id === restored)) select(restored);
}

/** In the update that follows, what moves glides to its new place, and what comes or goes fades. */
export const glide = () =>
  LayoutAnimation.configureNext({
    duration: 220,
    create: { type: "easeOut", property: "opacity" },
    update: { type: "easeOut" },
    delete: { type: "easeOut", property: "opacity", duration: 140 },
  });

/** Whether a thread is from someone who waits to be let in. */
export const strange = ({ place }: Thread) => place === "screener";

/** Whether a thread is out of the way, so that what is left to do is to bring it back. */
export const filed = ({ place }: Thread) => place !== "inbox" && place !== "later";

/** What an action works on unless it is told: the threads that were picked, or the open one. */
export const inHand = () => (picked().size ? picks() : conversation() ? [conversation()!.thread] : []);

/** Moves threads somewhere else and goes on to the next one. Gives the batch that takes it back. */
export function put(change: Change, them = inHand()) {
  if (!them.length) return null;
  const [{ id }] = them;
  const next = them.length > 1 ? null : id === selected() ? neighbour(id) : selected();
  let made: string | null = null;
  glide();
  batch(() => {
    const work = () => {
      const outcome = engine.act(change, them);
      made = outcome.batch;
      return outcome;
    };
    if (attempt(work) && id !== next) select(next);
  });
  return made;
}

function file(change: Change, said: string, them = inHand()) {
  const made = put(change, them);
  if (made) offer(them.length > 1 ? t(`did.${change.to}`, { count: them.length }) : said, () => revert(made));
}

export const finish = (them?: Thread[]) => file({ to: "done" }, t("said.done"), them);
export const toInbox = (them?: Thread[]) => file({ to: "inbox" }, t("said.inbox"), them);
export const trash = (them?: Thread[]) => file({ to: "trash" }, t("said.trash"), them);
export const spam = (them?: Thread[]) => file({ to: "spam" }, t("said.spam"), them);
export const later = (until: number | null, them?: Thread[]) =>
  file({ to: "later", until }, until ? t("said.later", { time: moment(until, true) }) : t("said.someday"), them);

/** Changes threads where they are. */
function mark(change: Change, them: Thread[]) {
  if (them.length) attempt(() => engine.act(change, them));
}

export const togglePin = (them = inHand()) => mark({ to: them.every((one) => one.pinned) ? "unpin" : "pin" }, them);
export const toggleMute = (them = inHand()) => mark({ to: them.every((one) => one.muted) ? "unmute" : "mute" }, them);
export function toggleRead(them = inHand()) {
  clearTimeout(reading);
  mark({ to: them.some((one) => one.unread) ? "read" : "unread" }, them);
}

/** Clears a part of the inbox at once: what machines sent, or what is older than two weeks. Pinned threads stay. */
export function sweep(what: "machines" | "old") {
  const count = counts()[what];
  if (!count) return;
  glide();
  if (!attempt(() => engine.sweep(what, account()), t(`said.${what}`, { count }))) return;
  if (what === "machines") machinesOpen.set(false);
  if (page() === "inbox" && conversation()?.thread.place !== "inbox") select(null);
}

export const toggleMachines = () => {
  glide();
  machinesOpen.update((open) => !open);
};

function decide(change: "welcome" | "block", them = inHand()) {
  if (!them.length) return;
  const [{ id, address, senders }] = them;
  const addresses = [...new Set(them.map((thread) => thread.address))];
  const next = them.length > 1 ? null : neighbour(id);
  const made: string[] = [];
  glide();
  const done = attempt(() => {
    for (const address of addresses) {
      const { batch } = engine[change](address);
      if (batch) made.push(batch);
    }
  });
  if (!done || !made.length) return;
  const count = addresses.length;
  const said = count > 1 ? t(`did.${change}`, { count }) : spaced(t(`said.${change}`, { name: senders[0] || address }));
  offer(said, () => made.forEach(revert));
  select(next);
}
export const welcome = (them?: Thread[]) => decide("welcome", them);
export const block = (them?: Thread[]) => decide("block", them);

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

/** Shows the mailbox that is open now. */
export function settled(open: Mailbox["mailbox"]) {
  batch(() => {
    mailbox.set(open);
    account.set(null);
    if (!open) {
      following.set(null);
      accounts.set([]);
      fetching.set({});
      unread.set(0);
    }
    go("inbox");
  });
}

let closing = false;

/** Shows what there is once the mailbox is closed, or the same one if that does not work. */
export async function closed(work: Promise<Mailbox>) {
  closing = true;
  try {
    settled((await work).mailbox);
  } finally {
    closing = false;
    load();
  }
}

export function start() {
  listen((event) => {
    // What is still heard of a mailbox that is closed, or about to be, comes too late.
    if (closing || !mailbox()) return;
    if (event.type === "changed") load();
    else if (event.type === "progress") {
      const { [event.accountId]: _, ...others } = fetching();
      const { done, total } = event;
      fetching.set(done < total ? { ...others, [event.accountId]: { done, total } } : others);
    } else if (event.type === "refused") complain(t("said.refused", { why: event.why }));
    else for (const heard of happened) heard(event);
  });
  settled(engine.open().mailbox);
}

export const lookAround = () => settled(engine.openSample(locale().startsWith("zh")).mailbox);
