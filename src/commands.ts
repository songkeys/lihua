// The command palette's commands: what the menus do, and what is too rare for them.
import { t } from "nsh/i18n";
import type { Choice } from "../ui/Panel";
import type { IconName } from "../ui/icons";
import { askLater } from "./later";
import { answer, compose, forward } from "./letters";
import * as mail from "./mail";
import { openOriginal, unsubscribe } from "./reader";
import { openSettings, signingIn } from "./windows";

const pages: [mail.Page, IconName, string?][] = [
  ["inbox", "inbox", "1"],
  ["later", "clock", "2"],
  ["done", "circle-check", "3"],
  ["screener", "user-round-plus", "4"],
  ["drafts", "file-pen"],
  ["sent", "send"],
  ["spam", "octagon-alert"],
  ["trash", "trash-2"],
  ["activity", "bot", "a"],
];

/** English names beside the translated ones, so both find a command. */
const english = (id: string) => [id.replace(/([A-Z])/g, " $1").toLowerCase()];

export function commands(): Choice[] {
  const out: Choice[] = [];
  const add = (group: string, id: string, label: string, icon: IconName, run: () => void, shortcut?: string) =>
    out.push({ id, label, icon, shortcut, group, keywords: english(id), run });

  const thread = mail.conversation()?.thread;
  if (thread) {
    const here = t("palette.thread");
    const filed = thread.place !== "inbox" && thread.place !== "later";
    if (filed) add(here, "moveToInbox", t("act.inbox"), "inbox", () => mail.toInbox());
    else {
      add(here, "done", t("act.done"), "check", () => mail.finish(), "e");
      add(here, "later", t("act.later…"), "clock", () => askLater(), "h");
    }
    add(here, "reply", t("act.reply"), "reply", () => answer(false), "r");
    add(here, "replyAll", t("act.replyAll"), "reply-all", () => answer(true), "shift+r");
    add(here, "forward", t("act.forward"), "forward", () => forward(), "f");
    add(here, "pin", t(thread.pinned ? "act.unpin" : "act.pin"), "pin", () => mail.togglePin(), "p");
    add(here, "mute", t(thread.muted ? "act.unmute" : "act.mute"), "bell-off", () => mail.toggleMute());
    add(here, "unread", t(thread.unread ? "act.read" : "act.unread"), "mail", () => mail.toggleRead(), "u");
    const message = mail.conversation()!.messages.findLast((m) => !m.outgoing);
    if (message) add(here, "original", t("act.original"), "newspaper", () => openOriginal(message));
    if (message?.unsubscribe) add(here, "unsubscribe", t("act.unsubscribe"), "mail-x", () => unsubscribe(message));
    add(here, "block", t("act.block"), "ban", () => mail.block());
    add(here, "spam", t("act.spam"), "octagon-alert", () => mail.spam());
    add(here, "trash", t("act.trash"), "trash-2", () => mail.trash(), "backspace");
  }

  const app = t("palette.app");
  add(app, "compose", t("compose"), "square-pen", () => compose(), "mod+n");
  add(app, "undo", t("undo"), "undo-2", () => mail.undo(), "z");
  if (mail.counts().inbox) add(app, "doneOlder", t("command.older"), "check-check", () => mail.finishOlder(14));
  add(app, "addAccount", t("account.add…"), "plus", () => signingIn.set({ account: null }));
  add(app, "settings", t("settings…"), "settings", () => openSettings(), "mod+,");

  for (const [page, icon, shortcut] of pages) {
    if (page !== "screener" || mail.settings().screener) {
      add(t("palette.go"), page, t(`page.${page}`), icon, () => mail.go(page), shortcut);
    }
  }
  return out;
}
