// What whoever works on Lihua can try out in the app itself, on a page of its settings: the first day with it, what
// servers may say then, and how it tells of things. The app that is published has no such page.
import { appInfo, batch, Notifications, signal } from "nsh";
import { t } from "nsh/i18n";
import process from "process";
import { complain, trying } from "../ui/Toast";
import { front, tell } from "./alerts";
import { forget, tidy } from "./letters";
import { closed } from "./mail";
import { engine, type Mailbox, type Message, type Problem, Refusal, type SignIn, type Thread } from "./native";
import { loadPrefs, onlyTry, setHeardOfDone, setHeardOfTray } from "./prefs";
import { discard } from "./signin";
import { chinese, hostOf } from "./text";
import { showMain } from "./windows";

const { version, build, development } = appInfo();
/** What a package is given that is there to be tried out: the commit it was built from. */
const { LIHUA_DEV: commit } = process.env;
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

/** Mail that `preview` made up, by its id. The notices ask whether it still waits, and for the code in it. */
const made = new Map<string, Thread>();

if (developing) {
  const { head, fromMicrosoft } = engine;
  Object.assign(engine, {
    head: (id) => made.get(id) ?? head(id),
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

/** Tells of made-up mail, in the window that the user is in or by the system. */
export async function preview(kind: (typeof kinds)[number], bySystem: boolean) {
  if (bySystem && (await Notifications.requestPermission()) === "denied") return complain(t("settings.silenced.note"));
  const name = t(`devtools.${kind}.from`);
  const thread = {
    id: `thr_made_${kind}`,
    place: kind === "stranger" ? "screener" : "inbox",
    kind: kind === "code" ? "code" : kind === "invitation" ? "invitation" : "person",
    senders: [name],
    address: `${kind}@example.com`,
    subject: t(`devtools.${kind}.subject`),
    snippet: t(`devtools.${kind}.text`),
    unread: true,
    code: kind === "code" ? "482913" : null,
  } as Thread;
  made.set(thread.id, thread);
  const start = new Date().setHours(39, 0, 0, 0);
  const meeting = { method: "request", uid: thread.id, one: null, start, end: start + 3_600_000, allDay: false };
  const message = { id: thread.id, outgoing: false, meeting: kind === "invitation" ? meeting : null } as Message;
  tell(thread, [message], kind === "due", bySystem ? undefined : front());
}
