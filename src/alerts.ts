// How Lihua gets the user's attention outside its windows: a notification for
// mail they want to hear about, and the number on the Dock.
import { effect, Notifications, Storage } from "nsh";
import { Window } from "nsh/desktop";
import { t } from "nsh/i18n";
import { copyCode } from "./files";
import { failure, openDraft } from "./letters";
import { awaits, conversation, drafts, loads, mailbox, onHappened, reveal, strange, stuck, unread } from "./mail";
import { deed, time } from "./meetings";
import { engine, type Draft } from "./native";
import { face, spaced } from "./text";
import { toast } from "../ui/Toast";
import { touch } from "../ui/touch";
import { mainOpen, showMain } from "./windows";

/** Whether the user has the mail before them, and sees what happens to it. A phone lets Lihua run only while they do. */
const watched = () => touch || (mainOpen() && Boolean(Window.get("main")?.state()?.focused));

/**
 * A notification. It goes by the id of its conversation, or by that of a letter that did not leave. What is `back` was
 * read before.
 */
type Told = { id: string; back: boolean };
/** Those that the system still has. It keeps them when Lihua quits, so Lihua has to know them when it is opened again. */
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

function tell(id: string, title: string, body: string, back = false) {
  const told = { id, back };
  // It may lie open here already, or have been read on another device.
  if (!holds(told)) return;
  keep([...lying.filter((one) => one.id !== id), told]);
  void Notifications.show({ id, title, body });
}

/** Takes away what is no news any more, since it was read or dealt with here or on another device. */
function sweep() {
  const still = lying.filter(holds).slice(-MOST);
  if (still.length === lying.length) return;
  for (const one of lying) if (!still.includes(one)) void Notifications.close(one.id);
  keep(still);
}

export function alerts() {
  if (!touch) {
    effect(() => {
      if (mailbox() === "own") void Notifications.requestPermission();
    });
    effect(() => void Notifications.setBadge(unread()));
  }
  void Storage.getItem("told").then((told) => {
    lying = [...(JSON.parse(told ?? "[]") as Told[]), ...lying];
    sweep();
  });
  effect(() => (mailbox(), loads(), conversation(), watched(), sweep()));
  onHappened((event) => {
    if (event.type === "notSent" && !watched()) {
      const draft = drafts().find(({ id }) => id === event.draftId);
      if (draft) tell(about(draft), failure(draft), draft.subject || t("draft.untitled"));
      return;
    }
    if (event.type !== "arrived" && event.type !== "due") return;
    const { thread, messages } = engine.thread(event.threadId);
    const subject = thread.subject || t("draft.untitled");
    const due = event.type === "due" && t(awaits(thread) ? "alert.unanswered" : "alert.due", { subject });
    if (touch) {
      // Phones get no notifications yet. New mail is seen in the list there, but what is back is no news in it.
      if (due) toast(due, { label: t("open"), run: () => reveal(thread.id) });
      return;
    }
    const name = face(thread);
    const last = messages.at(-1)!;
    const meeting = last.outgoing ? null : last.meeting;
    const title = strange(thread)
      ? t("alert.stranger", { name })
      : meeting
        ? spaced(`${name} ${deed(last, messages)}`)
        : name;
    const what = thread.code
      ? t("alert.code", { code: thread.code })
      : `${subject}\n${meeting ? time(meeting) : thread.snippet}`;
    // Also while Lihua is in front. Who reads or writes a letter does not look at the list, and one that comes to the
    // conversation that lies open waits below it until they turn to it.
    tell(thread.id, title, due || what, Boolean(due));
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
