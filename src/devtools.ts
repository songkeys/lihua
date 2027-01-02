// What whoever works on Lihua can try out in the app itself, on a page of its settings: the first day with it, what
// servers may say then, and how it tells of things. The app that is published has no such page.
import { appInfo, batch, Notifications, signal } from "nsh";
import { t } from "nsh/i18n";
import process from "process";
import { complain, trying } from "../ui/Toast";
import { front, tell } from "./alerts";
import { forget, tidy } from "./letters";
import { accounts, closed, happen, load, settings } from "./mail";
import {
  type Draft,
  engine,
  type Mailbox,
  type Message,
  type Problem,
  Refusal,
  type Seen,
  type SignIn,
  type Thread,
  type Way,
} from "./native";
import { loadPrefs, onlyTry, setHeardOfDone, setHeardOfTray } from "./prefs";
import { discard } from "./signin";
import { chinese, hostOf } from "./text";
import { showMain } from "./windows";

const { version, build, development } = appInfo();
/** What a package is given that is there to be tried out: the commit it was built from. */
const commit = process.env.LIHUA_DEV ?? "try";
/** Whether this is one, or was started from its source. */
export const developing = development || Boolean(commit);
export const running = [version, `(${build})`, commit].filter(Boolean).join(" ");

/** Whether it is the first day once more. The user's own mail and what they chose wait meanwhile. */
export const anew = signal(false);

/** How many sign-ins are at work. They bring mail to where the user is, who has to stay there until then. */
const coming = signal(0);
export const busy = () => coming() > 0;

async function during<T>(work: Promise<T>) {
  coming.set(coming() + 1);
  try {
    return await work;
  } finally {
    coming.set(coming() - 1);
  }
}

/** Begins with that, or goes back to what is the user's own. */
export const beginAnew = (on: boolean) =>
  trying(async () => {
    tidy();
    discard();
    if (on) onlyTry();
    await closed(engine.beginAnew(on));
    forget();
    if (!on) await loadPrefs();
    batch(() => {
      anew.set(on);
      if (on) {
        // What they have heard of once they hear of again.
        setHeardOfDone(false);
        setHeardOfTray(false);
      }
      showMain();
    });
  });

/**
 * What servers say on that day to whoever signs in: they are really asked, let everybody in, have no room for them,
 * refuse the password, or do not answer, be it the mail service or Lihua's own.
 */
export const sayings = ["asked", "open", "full", "refused", "silent", "gone"] as const;
export const saying = signal<(typeof sayings)[number]>("asked");

const refusal = (kind: Problem["kind"], host: string) => new Refusal({ kind, host, said: null, text: "" });

/** The same request, which gets the answer that was chosen for as long as it is that day. */
const pretending =
  <A extends unknown[], T>(ask: (...of: A) => Promise<T>, answer: (...of: A) => T) =>
  (...of: A) => {
    if (!anew() || saying() === "asked") return during(ask(...of));
    return during(new Promise((over) => setTimeout(over, 900)).then(() => answer(...of)));
  };

function letIn(host: string, wrong: Problem["kind"]): Mailbox {
  if (saying() === "refused") throw refusal(wrong, host);
  if (saying() === "silent") throw refusal("unreachable", host);
  engine.openSample(chinese(), t("letter.subject"), t("letter.greeting"));
  return { mailbox: "own" };
}

const withMailbox = ({ server }: SignIn) =>
  letIn("imap" in server ? server.imap.host : "outlook.office365.com", "password");

/** Mail that `preview` made up, by its id. The notices ask whether it still waits, for the code in it and what to do. */
const made = new Map<string, { thread: Thread; ways: Way[] }>();

/** Letters that `assist` has an assistant send, by their ids. Only the app believes in them, and they go nowhere. */
const pretended = new Map<string, Draft>();

/** Does that to such a letter, which the engine has never heard of, or has the engine do it to one of its own. */
const either =
  <A extends unknown[], T>(
    real: (draft: Seen, ...how: A) => T,
    becomes: (its: Draft, ...how: A) => Partial<Draft> | null,
  ) =>
  (draft: Seen, ...how: A) => {
    const its = pretended.get(draft.id);
    if (!its) return real(draft, ...how);
    const now = becomes(its, ...how);
    if (now) pretended.set(its.id, { ...its, ...now, version: crypto.randomUUID(), updatedAt: Date.now() });
    else pretended.delete(its.id);
    return pretended.get(its.id) as T;
  };

if (developing) {
  const { head, ways, thread, tidy: sweep, fromMicrosoft, drafts, write } = engine;
  Object.assign(engine, {
    drafts: () => [...pretended.values(), ...drafts()],
    write: (over, words) => {
      const its = [...pretended.values()].find(({ version }) => version === over);
      return its ? either(engine.unsend, () => ({ ...words, state: "editing" }))(its) : write(over, words);
    },
    send: either(engine.send, ({ state }, at) => {
      // The user has their time to take it back, unless it was about to leave already.
      const lasts = state === "queued" ? 0 : settings().undoSendSeconds * 1000;
      return { state: "queued", agent: null, sendAt: at ?? Date.now() + lasts };
    }),
    unsend: either(engine.unsend, () => ({ state: "waiting", sendAt: null })),
    decline: either(engine.decline, (_, feedback) => ({ state: "declined", feedback })),
    reconsider: either(engine.reconsider, () => ({ state: "waiting", feedback: null })),
    discard: either(engine.discard, () => null),
    head: (id) => made.get(id)?.thread ?? head(id),
    ways: (id) => made.get(id)?.ways ?? ways(id),
    thread: (id) => {
      if (made.has(id)) throw new Error(t("devtools.made"));
      return thread(id);
    },
    // A phone's engine would take away what was told of made-up mail at once, since none of it waits for anybody.
    tidy: async (open) => {
      if (!made.size) await sweep(open);
    },
    about: pretending(engine.about, (typed) => {
      const server = typed.includes("://") ? typed : `https://${typed}`;
      if (saying() === "gone") throw refusal("unreachable", hostOf(server));
      return { server, open: saying() !== "full" };
    }),
    signIn: pretending(engine.signIn, withMailbox),
    enter: pretending(engine.enter, (_, who) => withMailbox(who)),
    join: pretending(engine.join, (server) => letIn(hostOf(server), "wrongCode")),
    fromMicrosoft: (link) => during(fromMicrosoft(link)),
  } satisfies Partial<typeof engine>);
}

/** What may come. */
export const kinds = ["letter", "stranger", "code", "invitation", "due"] as const;
/** The ways to deal with what is not simply a letter of somebody's. */
const special: Partial<Record<(typeof kinds)[number], Way[]>> = {
  stranger: ["welcome", "block"],
  code: ["copy"],
  invitation: ["accepted", "tentative", "declined"],
};

/** Tells of made-up mail, in the window that the user is in or by the system. */
export async function preview(kind: (typeof kinds)[number], bySystem: boolean) {
  if (bySystem && (await Notifications.requestPermission()) === "denied") return complain(t("settings.silenced.note"));
  const name = t(`devtools.${kind}.from`);
  const address = `${kind}@example.com`;
  const thread = {
    id: `thr_made_${kind}`,
    accountId: accounts()[0].id,
    place: kind === "stranger" ? "screener" : "inbox",
    kind: kind === "code" ? "code" : kind === "invitation" ? "invitation" : "person",
    senders: [name],
    address,
    subject: t(`devtools.${kind}.subject`),
    snippet: t(`devtools.${kind}.text`),
    unread: true,
    code: kind === "code" ? "482913" : null,
  } as Thread;
  made.set(thread.id, { thread, ways: special[kind] ?? ["reply", "done"] });
  const start = new Date().setHours(39, 0, 0, 0);
  const when = { start, end: start + 3_600_000, allDay: false };
  const meeting = { method: "request", uid: thread.id, one: null, ...when, organizer: { name, address } };
  const message = { id: thread.id, outgoing: false, meeting: kind === "invitation" ? meeting : null } as Message;
  tell(thread, [message], kind === "due", bySystem ? undefined : front());
}

/** Has an assistant send a made-up letter, which counts down as a real one does. */
export function assist() {
  const id = `drf_made_${crypto.randomUUID()}`;
  const [by] = accounts();
  const now = Date.now();
  pretended.set(id, {
    id,
    version: id,
    accountId: by.id,
    kind: "new",
    threadId: null,
    messageId: null,
    from: by.email,
    to: [{ name: t("devtools.letter.from"), address: "letter@example.com" }],
    cc: [],
    bcc: [],
    subject: t("devtools.letter.subject"),
    body: t("devtools.letter.text"),
    files: [],
    signature: null,
    answer: null,
    remindAt: null,
    state: "queued",
    sendAt: now + 60_000,
    agent: "claude-code",
    reason: t("devtools.sends.why"),
    feedback: null,
    error: null,
    updatedAt: now,
  });
  load();
  const timer = setInterval(() => {
    const draft = pretended.get(id);
    if (draft && (draft.state !== "queued" || draft.sendAt! > Date.now())) return;
    clearInterval(timer);
    if (!pretended.delete(id)) return;
    happen({ type: "sent", draftId: id, threadId: null });
    load();
  }, 500);
}
