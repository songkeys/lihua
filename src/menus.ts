// The menu bar and the menus under the pointer, in the system's own look.
import { Clipboard, effect, openUrl } from "nsh";
import { Menu, type MenuItem } from "nsh/desktop";
import { t } from "nsh/i18n";
import { askLater } from "./later";
import { answer, compose, forward } from "./letters";
import * as mail from "./mail";
import { filed } from "./mail";
import type { Message, Thread } from "./native";
import { openOriginal, unsubscribe } from "./reader";
import { openSettings, paletteOpen } from "./windows";

const line = { type: "separator" } as const;

/** Everything that can be done to threads. */
export function threadItems(them: Thread[], reading = false): MenuItem[] {
  return [
    ...(them.every(filed)
      ? [{ label: t("act.inbox"), symbol: "tray", onSelect: () => mail.toInbox(them) }]
      : [
          { label: t("act.done"), symbol: "checkmark.circle", shortcut: "e", onSelect: () => mail.finish(them) },
          { label: t("act.later…"), symbol: "clock", shortcut: "h", onSelect: () => askLater(them) },
        ]),
    line,
    {
      label: t(them.every((one) => one.pinned) ? "act.unpin" : "act.pin"),
      symbol: "pin",
      shortcut: "p",
      onSelect: () => mail.togglePin(them),
    },
    {
      label: t(them.some((one) => one.unread) ? "act.read" : "act.unread"),
      symbol: "envelope.badge",
      shortcut: "u",
      onSelect: () => mail.toggleRead(them),
    },
    {
      label: t(them.every((one) => one.muted) ? "act.unmute" : "act.mute"),
      symbol: "bell.slash",
      onSelect: () => mail.toggleMute(them),
    },
    line,
    ...(reading ? readingItems() : []),
    { label: t("act.block"), symbol: "hand.raised", onSelect: () => mail.block(them) },
    { label: t("act.spam"), symbol: "exclamationmark.octagon", onSelect: () => mail.spam(them) },
    {
      label: t("act.trash"),
      symbol: "trash",
      destructive: true,
      shortcut: "backspace",
      onSelect: () => mail.trash(them),
    },
  ];
}

/** What only makes sense for the conversation that is open. */
function readingItems(): MenuItem[] {
  const message = mail.conversation()?.messages.findLast((m) => !m.outgoing);
  if (!message) return [];
  return [
    { label: t("act.original"), symbol: "doc.richtext", onSelect: () => openOriginal(message) },
    ...(message.unsubscribe
      ? [{ label: t("act.unsubscribe"), symbol: "envelope.open", onSelect: () => unsubscribe(message) }]
      : []),
    line,
  ];
}

export function messageItems(message: Message): MenuItem[] {
  return [
    { label: t("act.reply"), symbol: "arrowshape.turn.up.left", onSelect: () => answer(false, message) },
    { label: t("act.replyAll"), symbol: "arrowshape.turn.up.left.2", onSelect: () => answer(true, message) },
    { label: t("act.forward"), symbol: "arrowshape.turn.up.right", onSelect: () => forward(message) },
    line,
    { label: t("act.original"), symbol: "doc.richtext", onSelect: () => openOriginal(message) },
    { label: t("act.copyText"), symbol: "doc.on.doc", onSelect: () => Clipboard.writeText(message.text) },
    { label: t("act.copyAddress"), symbol: "at", onSelect: () => Clipboard.writeText(message.from.address) },
  ];
}

/** The menu bar follows the language and what is open. */
export const menuBar = () =>
  effect(() => {
    const them = mail.inHand();
    const none = !mail.conversation();
    Menu.setApplicationMenu([
      { label: t("menu.app"), submenu: [{ label: t("settings…"), shortcut: "mod+,", onSelect: () => openSettings() }] },
      {
        label: t("menu.file"),
        submenu: [{ label: t("compose"), shortcut: "mod+n", onSelect: () => compose() }, line, { role: "close" }],
      },
      {
        label: t("menu.view"),
        submenu: [
          ...(["inbox", "later", "done", "screener", "drafts", "sent", "spam", "trash"] as const).map(
            (page, index) => ({
              label: t(`page.${page}`),
              checked: mail.page() === page,
              shortcut: `mod+${index + 1}`,
              onSelect: () => mail.go(page),
            }),
          ),
          line,
          { label: t("search"), shortcut: "mod+f", onSelect: () => mail.search("") },
          { label: t("palette"), shortcut: "mod+k", onSelect: () => paletteOpen.set(true) },
          { label: t("page.activity"), checked: mail.page() === "activity", onSelect: () => mail.go("activity") },
          line,
          { role: "toggleFullScreen" },
        ],
      },
      {
        label: t("menu.message"),
        submenu: [
          { label: t("act.reply"), shortcut: "mod+r", disabled: none, onSelect: () => answer(false) },
          { label: t("act.replyAll"), shortcut: "mod+shift+r", disabled: none, onSelect: () => answer(true) },
          { label: t("act.forward"), shortcut: "mod+shift+f", disabled: none, onSelect: () => forward() },
          line,
          ...(them.length ? threadItems(them, !none).map(plain) : [{ label: t("act.done"), disabled: true }]),
        ],
      },
      {
        label: t("menu.help"),
        submenu: [{ label: t("menu.source"), onSelect: () => openUrl("https://github.com/songkeys/lihua") }],
      },
    ]);
  });

/** The app's own keys handle plain letters; the menu bar only names them. */
const plain = (item: MenuItem): MenuItem => ("shortcut" in item ? { ...item, shortcut: undefined } : item);
