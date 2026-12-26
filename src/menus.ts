// The menu bar and the menus under the pointer, in the system's own look.
import { Clipboard, effect, openUrl } from "nsh";
import { Menu, type MenuItem } from "nsh/desktop";
import { t } from "nsh/i18n";
import { pages } from "./commands";
import { choosePicture, onStamp, removePicture } from "./faces";
import { askLater } from "./later";
import { answer, compose, forward, writing } from "./letters";
import * as mail from "./mail";
import { caught, filed, fromOthers, strange } from "./mail";
import type { Message, Thread } from "./native";
import { resizeText } from "./prefs";
import { laidOut, turn, unsubscribe } from "./reader";
import { keyOf, type Shortcut, shortcuts } from "./shortcuts";
import { inSettings, openSettings, paletteOpen, showMain } from "./windows";

const line = { type: "separator" } as const;

/** Names the keys of a command: in the menu bar, where they also work from, only those that always do. */
const key = (what: Shortcut, bar: boolean) => (bar ? (shortcuts[what][0] ?? undefined) : keyOf(what));

/** Everything that can be done to threads, from the menu `bar` or under the pointer. */
export function threadItems(them: Thread[], { reading = false, bar = false } = {}): MenuItem[] {
  const all = (are: (one: Thread) => unknown) => them.length > 0 && them.every(are);
  const [one] = them;
  return [
    ...(all(filed)
      ? []
      : [
          {
            label: t("act.done"),
            symbol: "checkmark.circle",
            shortcut: key("done", bar),
            onSelect: () => mail.finish(them),
          },
          { label: t("act.later…"), symbol: "clock", shortcut: key("later", bar), onSelect: () => askLater(them) },
        ]),
    ...(all(strange)
      ? [
          {
            label: t("act.welcome"),
            symbol: "checkmark",
            shortcut: key("welcome", bar),
            onSelect: () => mail.welcome(them),
          },
        ]
      : all(({ place }) => place !== "inbox")
        ? [{ label: t("act.inbox"), symbol: "tray", onSelect: () => mail.toInbox(them) }]
        : []),
    line,
    ...(all(filed)
      ? []
      : [
          {
            label: t(all((one) => one.pinned) ? "act.unpin" : "act.pin"),
            symbol: "pin",
            shortcut: key("pin", bar),
            onSelect: () => mail.togglePin(them),
          },
        ]),
    ...(all(strange)
      ? []
      : [
          {
            label: t(all((one) => one.muted) ? "act.unmute" : "act.mute"),
            symbol: "bell.slash",
            onSelect: () => mail.toggleMute(them),
          },
        ]),
    {
      label: t(them.some((one) => one.unread) ? "act.read" : "act.unread"),
      symbol: "envelope.badge",
      shortcut: key("read", bar),
      onSelect: () => mail.toggleRead(them),
    },
    line,
    ...(reading ? readingItems(bar) : []),
    ...(them.length === 1 && !strange(one) && fromOthers(one)
      ? [
          {
            label: t(mail.byHand(one) ? "act.machine" : "act.person"),
            symbol: "person",
            onSelect: () => mail.sort(one),
          },
          ...(one.kind === "person" && !caught(one) ? pictureItems(one.address) : []),
        ]
      : []),
    ...(all(fromOthers) ? [{ label: t("act.block"), symbol: "hand.raised", onSelect: () => mail.block(them) }] : []),
    ...(all(({ place }) => place === "spam")
      ? []
      : [{ label: t("act.spam"), symbol: "exclamationmark.octagon", onSelect: () => mail.spam(them) }]),
    ...(all(({ place }) => place === "trash")
      ? []
      : [
          {
            label: t("act.trash"),
            symbol: "trash",
            destructive: true,
            // Not from the menu bar, or it would be taken from whoever types.
            shortcut: bar ? undefined : keyOf("trash"),
            onSelect: () => mail.trash(them),
          },
        ]),
  ];
}

/** What a person's stamp shows. */
const pictureItems = (address: string): MenuItem[] => [
  { label: t("act.picture…"), symbol: "photo", onSelect: () => void choosePicture(address) },
  ...(onStamp(address)
    ? [{ label: t("act.picture.none"), symbol: "photo.slash", onSelect: () => void removePicture(address) }]
    : []),
];

/** What only makes sense for the conversation that is open. */
function readingItems(bar: boolean): MenuItem[] {
  const open = mail.conversation();
  if (!open || open.main.outgoing) return [];
  const message = open.main;
  const items = [
    ...wayItem(message),
    ...(message.unsubscribe
      ? [{ label: t("act.unsubscribe"), symbol: "envelope.open", onSelect: () => unsubscribe(message) }]
      : []),
  ];
  return [
    // The menu bar has these for every letter.
    ...(bar || strange(open.thread) ? [] : [...writingItems(message), line]),
    ...(items.length ? [...items, line] : []),
  ];
}

/** Shows a letter that came as a page as it was sent, or by its words alone. */
function wayItem(message: Message): MenuItem[] {
  const label = t(laidOut(message) ? "act.words" : "act.original");
  return message.page ? [{ label, symbol: "doc.richtext", onSelect: () => turn(message) }] : [];
}

const writingItems = (message: Message): MenuItem[] => [
  // Whoever was not let in yet gets no answer.
  ...(strange(mail.conversation()!.thread)
    ? []
    : [
        { label: t("act.reply"), symbol: "arrowshape.turn.up.left", onSelect: () => answer(false, message) },
        { label: t("act.replyAll"), symbol: "arrowshape.turn.up.left.2", onSelect: () => answer(true, message) },
      ]),
  { label: t("act.forward"), symbol: "arrowshape.turn.up.right", onSelect: () => forward(message) },
];

export function messageItems(message: Message): MenuItem[] {
  return [
    ...writingItems(message),
    line,
    ...wayItem(message),
    { label: t("act.copyText"), symbol: "doc.on.doc", onSelect: () => Clipboard.writeText(message.text) },
    { label: t("act.copyAddress"), symbol: "at", onSelect: () => Clipboard.writeText(message.from.address) },
  ];
}

/** For what the main window shows, which may lie behind another one or be closed. */
const inMain = (show: () => void) => () => {
  show();
  showMain();
};

/** The menu bar follows the language and what is open. */
export const menuBar = () =>
  effect(() => {
    const them = mail.inHand();
    const away = !mail.mailbox();
    /** Keys such as ⌘E are for the letter in hand: not while one is written, nor while the settings lie over it. */
    const none = !them.length || writing() !== null || inSettings();
    const nobody = none || them.every(strange);
    /** An answer that is being written can still be made one to all. */
    const answering = !inSettings() && writing()?.kind === "reply" && writing()!.place() === "beside";
    Menu.setApplicationMenu([
      {
        label: "Lihua",
        submenu: [
          { role: "about" },
          line,
          { label: t("settings…"), shortcut: key("settings", true), onSelect: () => openSettings() },
          line,
          { role: "hide" },
          { role: "hideOthers" },
          { role: "showAll" },
          line,
          { role: "quit" },
        ],
      },
      {
        label: t("menu.file"),
        submenu: [
          { label: t("menu.compose"), shortcut: key("compose", true), disabled: away, onSelect: () => compose() },
          {
            label: t("menu.fetch"),
            shortcut: key("fetch", true),
            disabled: mail.mailbox() !== "own",
            onSelect: mail.fetchMail,
          },
          line,
          // Not by its role: the menu with that is where the system lists the windows.
          { label: t("menu.close"), shortcut: "mod+w", onSelect: () => Menu.perform("close") },
        ],
      },
      {
        label: t("menu.edit"),
        submenu: [
          { role: "undo" },
          { role: "redo" },
          line,
          { role: "cut" },
          { role: "copy" },
          { role: "paste" },
          { role: "selectAll" },
        ],
      },
      {
        label: t("menu.view"),
        submenu: [
          ...pages.map(([page, , opens]) => ({
            label: t(`page.${page}`),
            checked: mail.page() === page,
            shortcut: key(opens, true),
            disabled: away,
            onSelect: inMain(() => mail.go(page)),
          })),
          line,
          {
            label: t("search"),
            shortcut: key("search", true),
            disabled: away,
            onSelect: inMain(() => mail.search("")),
          },
          {
            label: t("palette"),
            shortcut: key("palette", true),
            disabled: away,
            onSelect: inMain(() => paletteOpen.set(true)),
          },
          ...(mail.agents().length
            ? [
                {
                  label: t("page.activity"),
                  checked: mail.page() === "activity",
                  disabled: away,
                  onSelect: inMain(() => mail.go("activity")),
                },
              ]
            : []),
          line,
          { label: t("menu.larger"), shortcut: "mod+plus", onSelect: () => resizeText(1) },
          { label: t("menu.smaller"), shortcut: "mod+minus", onSelect: () => resizeText(-1) },
          line,
          { role: "toggleFullScreen" },
        ],
      },
      {
        label: t("menu.message"),
        submenu: [
          { label: t("act.reply"), shortcut: key("reply", true), disabled: nobody, onSelect: () => answer(false) },
          {
            label: t("act.replyAll"),
            shortcut: key("replyAll", true),
            disabled: nobody && !answering,
            onSelect: () => answer(true),
          },
          { label: t("act.forward"), shortcut: key("forward", true), disabled: none, onSelect: () => forward() },
          line,
          ...threadItems(them, { reading: mail.conversation() !== null, bar: true }).map((item) =>
            "label" in item ? { ...item, disabled: none } : item,
          ),
        ],
      },
      {
        label: t("menu.window"),
        submenu: [
          { role: "minimize" },
          { role: "zoom" },
          line,
          { label: t("menu.main"), shortcut: "mod+0", onSelect: showMain },
        ],
      },
      {
        label: t("menu.help"),
        submenu: [{ label: t("menu.source"), onSelect: () => openUrl("https://github.com/songkeys/lihua") }],
      },
    ]);
    Menu.setDockMenu([{ label: t("menu.compose"), disabled: away, onSelect: () => compose() }]);
  });
