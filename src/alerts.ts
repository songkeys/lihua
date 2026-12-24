// How Lihua gets the user's attention outside its windows: a notification for
// mail they would want to hear about, and the number on the Dock.
import { effect, Notifications } from "nsh";
import { Window } from "nsh/desktop";
import { t } from "nsh/i18n";
import { copyCode } from "./files";
import { conversation, mailbox, onHappened, reveal, unread } from "./mail";
import { engine } from "./native";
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

  onHappened((event) => {
    // Someone looking at the inbox sees it come in.
    if (event.type !== "arrived" || (mainOpen() && Window.get("main")?.state()?.focused)) return;
    const { thread } = engine.thread(event.threadId);
    void Notifications.show({
      id: thread.code ? `code:${thread.code}` : thread.id,
      title: thread.senders.findLast((name) => name) ?? thread.address,
      body: thread.code ? t("alert.code", { code: thread.code }) : `${thread.subject}\n${thread.snippet}`,
    });
  });

  Notifications.on("press", ({ id }) => {
    if (id.startsWith("code:")) return copyCode(id.slice(5));
    showMain();
    reveal(id);
  });
}
