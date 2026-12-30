// How Lihua tells the user of mail they want to hear about: in its window while they are in one, or else by a
// notification of the system. And the number on the Dock.
import { effect, lifecycle, Notifications, platform, Storage } from "nsh";
import { focusedWindow } from "nsh/desktop";
import { t } from "nsh/i18n";
import { copyCode } from "./files";
import { failure, openDraft } from "./letters";
import { awaits, conversation, drafts, loads, mailbox, onHappened, reveal, strange, stuck, unread } from "./mail";
import { deed, time } from "./meetings";
import { engine, type Draft, type Message, type Thread } from "./native";
import { face, spaced } from "./text";
import { passing } from "../ui/Toast";
import { touch } from "../ui/touch";
import { showMain } from "./windows";

/** The window of Lihua that the user is in, if any. A phone has only one, and lets Lihua run only while they see it. */
const front = () => (touch ? "main" : focusedWindow()?.id);
/** Whether they have the mail before them, and see what happens to it. */
const watched = () => front() === "main";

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

const about = (draft: Draft) => `draft:${draft.id}`;

/** Whether it still tells of something that waits for the user. */
function holds({ id, back }: Told) {
  if (id.startsWith("draft:")) return drafts().some((draft) => about(draft) === id && stuck(draft));
  try {
    const { place, unread } = engine.head(id);
    const seen = back ? watched() && conversation()?.thread.id === id : !unread;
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

/** Has the system tell of it. On a Mac what a letter is called stands out there. */
function notify({ id, back }: Told, { title, subject, text }: News) {
  keep([...lying.filter((one) => one.id !== id), { id, back }]);
  if (platform.os === "macos") void engine.notify(id, title, subject, text);
  else void Notifications.show({ id, title, body: [subject, text].filter(Boolean).join("\n") });
}

/** Takes away what is no news any more, since it was read or dealt with here or on another device. */
function sweep() {
  for (const { id } of notices.shown()) if (!holds(notices.of(id))) notices.hide(id);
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

export function alerts() {
  /** When the user turned to Lihua on a phone, or 0 while they are away. */
  let since = 0;
  if (touch) effect(() => void (since = lifecycle() === "active" ? Date.now() : 0));
  else {
    effect(() => {
      if (mailbox() === "own") void Notifications.requestPermission();
    });
    effect(() => void Notifications.setBadge(unread()));
  }
  void Storage.getItem("told").then((told) => {
    lying = [...(JSON.parse(told ?? "[]") as Told[]), ...lying];
    sweep();
  });
  effect(() => {
    mailbox();
    loads();
    conversation();
    watched();
    queueMicrotask(sweep);
  });
  onHappened((event) => {
    if (event.type === "notSent") {
      const draft = drafts().find(({ id }) => id === event.draftId);
      const subject = draft?.subject || t("draft.untitled");
      // Each of Lihua's windows says so itself.
      if (draft && !front()) notify({ id: about(draft), back: false }, { title: failure(draft), subject, text: "" });
      return;
    }
    if (event.type !== "arrived" && event.type !== "due") return;
    const { thread, messages } = engine.thread(event.threadId);
    const told = { id: thread.id, back: event.type === "due" };
    // It may have been read on another device already.
    if (!holds(told)) return;
    // What came to a phone long before is in the list that they see now. What just came may be why they are here.
    if (touch && !told.back && thread.date < (since || Date.now()) - 120_000) return;
    // Over the letter that lies open a line says that there is an answer.
    if (watched() && conversation()?.thread.id === thread.id) return;
    const news = newsOf(thread, messages, told.back);
    const window = front();
    if (window) return show({ ...told, ...news, thread, window });
    const { code } = thread;
    notify(told, code ? { ...news, subject: t("alert.code", { code }), text: t("alert.code.copy") } : news);
  });

  Notifications.on("press", ({ id }) => {
    const draft = drafts().find((one) => about(one) === id);
    const thread = id.startsWith("thr_");
    const code = thread && engine.head(id).code;
    if (code) return copyCode(code);
    showMain();
    if (draft) openDraft(draft);
    else if (thread) reveal(id);
  });
}
