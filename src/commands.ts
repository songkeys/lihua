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

  const open = mail.conversation();
  const them = mail.inHand();
  if (them.length) {
    const here = open ? t("palette.thread") : t("several", { count: them.length });
    if (!them.every(mail.filed)) {
      add(here, "done", t("act.done"), "check", () => mail.finish(), "e");
      add(here, "later", t("act.later…"), "clock", () => askLater(), "h");
    }
    if (them.every(mail.strange)) add(here, "letIn", t("act.welcome"), "check", () => mail.welcome(), "y");
    else if (them.every(({ place }) => place !== "inbox"))
      add(here, "moveToInbox", t("act.inbox"), "inbox", () => mail.toInbox());
    if (open) {
      add(here, "reply", t("act.reply"), "reply", () => answer(false), "r");
      add(here, "replyAll", t("act.replyAll"), "reply-all", () => answer(true), "shift+r");
      add(here, "forward", t("act.forward"), "forward", () => forward(), "f");
    }
    const [pinned, muted] = [them.every((one) => one.pinned), them.every((one) => one.muted)];
    const unread = them.some((one) => one.unread);
    add(here, "pin", t(pinned ? "act.unpin" : "act.pin"), "pin", () => mail.togglePin(), "p");
    add(here, "mute", t(muted ? "act.unmute" : "act.mute"), "bell-off", () => mail.toggleMute());
    add(here, "unread", t(unread ? "act.read" : "act.unread"), "mail", () => mail.toggleRead(), "u");
    const message = open?.messages.findLast((m) => !m.outgoing);
    if (message) add(here, "original", t("act.original"), "newspaper", () => openOriginal(message));
    if (message?.unsubscribe) add(here, "unsubscribe", t("act.unsubscribe"), "mail-x", () => unsubscribe(message));
    add(here, "block", t("act.block"), "ban", () => mail.block());
    add(here, "spam", t("act.spam"), "octagon-alert", () => mail.spam());
    add(here, "trash", t("act.trash"), "trash-2", () => mail.trash(), "backspace");
  }

  const app = t("palette.app");
  add(app, "compose", t("compose"), "square-pen", () => compose(), "mod+n");
  if (mail.mailbox() === "own") add(app, "fetch", t("fetch"), "refresh-cw", mail.fetchMail, "mod+shift+n");
  add(app, "undo", t("undo"), "undo-2", () => mail.undo(), "z");
  if (mail.counts().old) add(app, "sweep", t("command.old"), "check-check", () => mail.sweep("old"));
  add(app, "addAccount", t("account.add…"), "plus", () => signingIn.set({ account: null }));
  add(app, "settings", t("settings…"), "settings", () => openSettings(), "mod+,");

  for (const [page, icon, shortcut] of pages) {
    if (page !== "screener" || mail.settings().screener) {
      // Done is something to do with a letter as well as somewhere to go.
      add(t("palette.go"), `go ${page}`, t(`page.${page}`), icon, () => mail.go(page), shortcut);
    }
  }
  return out;
}
