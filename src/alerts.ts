// How Lihua tells the user of mail they want to hear about: in its window while they are in one, or else by a
// notification of the system. And the number on its icon.
import { Clipboard, effect, lifecycle, localeSettings, Notifications, platform, signal, Storage, untracked } from "nsh";
import { focusedWindow } from "nsh/desktop";
import { t } from "nsh/i18n";
import { cards, left, stop } from "./counting";
import { failure, goesTo } from "./letters";
import { turnTo } from "./links";
import { awaits, drafts, loads, mailbox, onHappened, spots, strange, stuck, unread } from "./mail";
import { deed, time } from "./meetings";
import { type Draft, engine, type Message, type Phrases, type Thread } from "./native";
import { assistant, face, spaced, written } from "./text";
import { floats } from "./windows";
import { passing, toast } from "../ui/Toast";
import { touch } from "../ui/touch";

/**
 * The window of Lihua that the user is in, if any. A phone has only one. While they do not see that, what happens is not
 * told here but by the engine, which a phone lets run without the app now and then.
 */
export const front = () => (touch ? "main" : focusedWindow()?.id);
/** The conversation that lies open in it. What happens to that they see. */
const watched = () =>
  lifecycle() === "background"
    ? undefined
    : spots()
        .find(({ window }) => window === front())
        ?.open()?.thread.id;

/**
 * Something told. It goes by the id of its conversation, or by that of a letter that did not leave. What is `back` was
 * read before.
 */
type Told = { id: string; back: boolean };
/** What is said of it: who it is from, what it is called, and how it begins. */
type News = { title: string; subject: string; text: string };

type Notice = Told & News & { thread: Thread; window: string };
/** What is told in Lihua's own windows, each in the one that the user was in when it came. */
export const notices = passing<Notice>(3);

/** The notifications that the system still has. It keeps them when Lihua quits, so Lihua has to know them later. */
let lying: Told[] = [];
function keep(all: Told[]) {
  lying = all;
  void Storage.setItem("told", JSON.stringify(all));
}
/** Nobody goes through more of them. */
const MOST = 50;

/** Whether the user has the system show none of Lihua's notifications. */
export const silenced = signal(false);

/** Whether it still tells of something that waits for the user. */
function holds({ id, back }: Told) {
  if (id.startsWith("drf_")) return drafts().some((draft) => draft.id === id && (stuck(draft) || left(draft)));
  try {
    const { place, unread } = engine.head(id);
    const seen = back ? watched() === id : !unread;
    return (place === "inbox" || place === "screener") && !seen;
  } catch {
    // It is gone, or the whole mailbox.
    return false;
  }
}

/** Tells of it in the window that the user is in, for some seconds, in place of what was told of the same letters. */
function show(notice: Notice) {
  for (const { id } of notices.shown()) if (notices.of(id).id === notice.id) notices.hide(id);
  notices.show(notice, 8000);
}

/** Has the system tell of it, and maybe offer to do something about it. */
function notify({ id, back }: Told, { title, subject, text }: News, actions?: { id: string; label: string }[]) {
  keep([...lying.filter((one) => one.id !== id), { id, back }]);
  void Notifications.show({ id, title, subtitle: subject, body: text, actions });
}

/** Takes away what is no news any more, since it was read or dealt with here or on another device. */
function sweep() {
  for (const { id } of notices.shown()) if (!holds(notices.of(id))) notices.hide(id);
  if (touch) return void engine.tidy(watched());
  const still = lying.filter(holds).slice(-MOST);
  if (still.length === lying.length) return;
  for (const one of lying) if (!still.includes(one)) void Notifications.close(one.id);
  keep(still);
}

/** What there is to say of the newest letter in a conversation, or of one that is `back`. */
function newsOf(thread: Thread, messages: Message[], back: boolean): News {
  const name = face(thread);
  const last = messages.at(-1)!;
  const meeting = last.outgoing ? null : last.meeting;
  const said = meeting ? spaced(`${name} ${deed(last, messages)}`) : name;
  const text = meeting ? time(meeting) : thread.snippet;
  return {
    title: strange(thread) ? t("alert.stranger", { name }) : said,
    subject: thread.subject || t("draft.untitled"),
    text: back ? t(awaits(thread) ? "unanswered" : "alert.due") : text,
  };
}

/** Tells of the newest letter in a conversation in a `window` of Lihua, or without one by the system. */
export function tell(thread: Thread, messages: Message[], back: boolean, window: string | undefined) {
  const told = { id: thread.id, back };
  const news = newsOf(thread, messages, back);
  if (window) return show({ ...told, ...news, thread, window });
  const { code } = thread;
  notify(told, code ? { ...news, subject: t("alert.code", { code }), text: t("alert.code.copy") } : news);
}

/** How Lihua says things now, for the engine to tell of mail while nothing of this runs. */
const phrases = (): Phrases => ({
  locale: `${written()}-u-hc-${localeSettings().hourCycle}`,
  mail: t("alert.mail"),
  stranger: t("alert.stranger", { name: "%{name}" }),
  code: t("alert.code", { code: "%{code}" }),
  due: t("alert.due"),
  unanswered: t("unanswered"),
  untitled: t("draft.untitled"),
  asks: t("meeting.asks"),
  moves: t("meeting.moves"),
  cancels: t("meeting.cancels"),
  accepted: t("meeting.comes.accepted"),
  tentative: t("meeting.comes.tentative"),
  declined: t("meeting.comes.declined"),
  notSent: t("said.notSent", { name: "%{name}" }),
  unsure: t("said.unsure", { name: "%{name}" }),
});

/**
 * Has the system tell of what assistants send, with a way to stop it, where that cannot lie over other apps. It lies in the
 * main window there, for whoever is in that.
 */
function tellOfSending() {
  const told = new Set<string>();
  const notifyOf = (draft: Draft) => {
    const title = spaced(t("float.who", { agent: assistant(draft.agent), names: goesTo(draft) }));
    const news = { title, subject: draft.subject || t("draft.untitled"), text: t("float.soon") };
    notify({ id: draft.id, back: false }, news, [{ id: "stop", label: t("draft.stop") }]);
  };
  effect(() => {
    for (const { draft } of cards()) {
      if (front() === "main" || told.has(draft.version) || !left(draft)) continue;
      told.add(draft.version);
      untracked(() => notifyOf(draft));
    }
  });
}

export function alerts() {
  /** When the user turned to Lihua on a phone, or 0 while they are away. */
  let since = 0;
  if (touch) {
    effect(() => void (since = lifecycle() === "active" ? Date.now() : 0));
    effect(() => {
      if (mailbox()) engine.leavePhrases(phrases());
    });
  }
  effect(() => {
    // The system asks them once. They may have changed it in its settings meanwhile.
    if (mailbox() === "own" && lifecycle() === "active")
      void Notifications.requestPermission().then((said) => silenced.set(said === "denied"));
  });
  effect(() => void Notifications.setBadge(unread()));
  void Storage.getItem("told").then((told) => {
    lying = [...(JSON.parse(told ?? "[]") as Told[]), ...lying];
    sweep();
  });
  effect(() => {
    mailbox();
    loads();
    watched();
    queueMicrotask(sweep);
  });
  if (platform.desktop && !floats) tellOfSending();
  onHappened((event) => {
    if (event.type === "notSent") {
      const draft = drafts().find(({ id }) => id === event.draftId);
      const subject = draft?.subject || t("draft.untitled");
      // Each of Lihua's windows says so itself.
      if (draft && !front()) notify({ id: draft.id, back: false }, { title: failure(draft), subject, text: "" });
      return;
    }
    if (event.type !== "arrived" && event.type !== "due") return;
    const { thread, messages } = engine.thread(event.threadId);
    const back = event.type === "due";
    // It may have been read on another device already.
    if (!holds({ id: thread.id, back })) return;
    // What came to a phone long before is in the list that they see now. What just came may be why they are here.
    if (touch && !back && thread.date < (since || Date.now()) - 120_000) return;
    // Over the letter that lies open a line says that there is an answer.
    if (watched() === thread.id) return;
    tell(thread, messages, back, front());
  });

  Notifications.on("press", ({ id, action }) => {
    const sends = drafts().find((draft) => draft.id === id && left(draft));
    if (action === "stop" && sends) stop(sends);
    // A phone turns to Lihua anyway, and there the letter has the code to copy.
    const code = !touch && id.startsWith("thr_") && engine.head(id).code;
    if (code) {
      void Clipboard.writeText(code);
      toast(t("said.copied", { code }), undefined, 2500);
    } else turnTo(id);
  });
}
