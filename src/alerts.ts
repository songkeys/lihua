// How Lihua gets the user's attention outside its windows: a notification for
// mail they would want to hear about, and the number on the Dock.
import { effect, Notifications } from "nsh";
import { Window } from "nsh/desktop";
import { t } from "nsh/i18n";
import { copyCode } from "./files";
import { failure, openDraft } from "./letters";
import { conversation, drafts, mailbox, onHappened, reveal, strange, unread } from "./mail";
import { deed, time } from "./meetings";
import { engine } from "./native";
import { face, spaced } from "./text";
import { toast } from "../ui/Toast";
import { mainOpen, showMain } from "./windows";

export function alerts() {
  effect(() => {
    if (mailbox() === "own") void Notifications.requestPermission();
  });
  // What was read is no news any more, here or on another device.
  effect(() => {
    void Notifications.setBadge(unread());
    if (!unread()) void Notifications.closeAll();
  });
  effect(() => {
    const open = conversation()?.thread;
    if (open && !open.unread) void Notifications.close(open.id);
  });

  /** Whether the user has the mail before them, and sees what happens to it. */
  const watched = () => mainOpen() && Window.get("main")?.state()?.focused;
  onHappened((event) => {
    if (event.type === "notSent" && !watched()) {
      const draft = drafts().find(({ id }) => id === event.draftId);
      if (!draft) return;
      return void Notifications.show({
        id: `draft:${draft.id}`,
        title: failure(draft),
        body: draft.subject || t("draft.untitled"),
      });
    }
    if (event.type !== "arrived" && event.type !== "due") return;
    const { thread, messages } = engine.thread(event.threadId);
    const subject = thread.subject || t("draft.untitled");
    const due = event.type === "due" && t("alert.due", { subject });
    if (watched()) {
      // Someone looking at the inbox sees new mail come in. What is back is no news, so that is said.
      if (due) toast(due, { label: t("open"), run: () => reveal(thread.id) });
      return;
    }
    const name = face(thread);
    const last = messages.at(-1)!;
    const meeting = last.outgoing ? null : last.meeting;
    const what = `${subject}\n${meeting ? time(meeting) : thread.snippet}`;
    void Notifications.show({
      id: thread.code ? `code:${thread.code}` : thread.id,
      title: strange(thread)
        ? t("alert.stranger", { name })
        : meeting
          ? spaced(`${name} ${deed(last, messages)}`)
          : name,
      body: due || (thread.code ? t("alert.code", { code: thread.code }) : what),
    });
  });

  Notifications.on("press", ({ id }) => {
    if (id.startsWith("code:")) return copyCode(id.slice(5));
    showMain();
    if (!id.startsWith("draft:")) return reveal(id);
    const draft = drafts().find((one) => one.id === id.slice(6));
    if (draft) openDraft(draft);
  });
}
