// The menu bar and the menus under the pointer, in the system's own look.
import { Clipboard, effect, openUrl } from "nsh";
import { Menu, type MenuItem } from "nsh/desktop";
import { t } from "nsh/i18n";
import { pages } from "./commands";
import { askLater, placeAt } from "./later";
import { answer, compose, forward, writing } from "./letters";
import * as mail from "./mail";
import { filed, fromOthers, strange } from "./mail";
import type { Message, Thread } from "./native";
import { hang } from "../ui/menu";
import { type Picture, pictureItems, taken } from "./pictures";
import { resizeText } from "./prefs";
import { laidOut, openLink, turn, unsubscribe } from "./reader";
import { choosing, keyOf, keysOf, type Shortcut } from "./shortcuts";
import { inSettings, openSettings, paletteOpen, showMain } from "./windows";

const line = { type: "separator" } as const;
/** Groups of items, with a line between those that have any. */
const parted = (...groups: MenuItem[][]): MenuItem[] =>
  groups.filter((items) => items.length).flatMap((items, at) => (at ? [line, ...items] : items));

/** Names the key of a command: in the menu bar, where it also works from, only the one that always does. */
const key = (what: Shortcut, bar: boolean) => (bar ? usual(keysOf(what)[0]) : keyOf(what));
/** The menu bar comes before the window, so it has no keys while one is chosen there. */
const usual = (key: string | null) => (choosing() ? undefined : (key ?? undefined));

/** The user's folders, to turn to one of them, each with how many there are not read yet. */
export const folderPages = (): MenuItem[] =>
  mail.folders().map((name) => {
    const count = mail.counts().folders[name];
    return {
      label: count ? `${name}　${count}` : name,
      checked: mail.folder() === name,
      onSelect: () => mail.go("folder", name),
    };
  });

/** The folders that threads can be put into. One that they are in already is ticked, and takes them out. */
const folderItems = (them: Thread[]): MenuItem[] =>
  mail.foldersFor(them).map((name) => ({
    label: name,
    checked: them.every(({ folders }) => folders.includes(name)),
    onSelect: () => mail.toFolder(name, them),
  }));

/** Where the button over the open letter stands that has a menu, by its name. */
export const MORE = "more";
/** Asks into which folder threads go, from that button if it is not asked elsewhere. */
export function askFolder(them = mail.inHand(), by = placeAt(MORE)) {
  const items = them.some(strange) ? [] : folderItems(them);
  if (by && items.length) void hang(by, items);
}

/**
 * Everything that can be done to threads, from the menu `bar` or under the pointer. Over the open letter it is only the
 * `rest`, since what is done most often has a button there.
 */
export function threadItems(them: Thread[], { reading = false, bar = false, rest = false } = {}): MenuItem[] {
  const all = (are: (one: Thread) => unknown) => them.length > 0 && them.every(are);
  const [one] = them;
  const [pinned, muted] = [all((one) => one.pinned), all((one) => one.muted)];
  const unread = them.some((one) => one.unread);
  const folders = all((one) => !strange(one)) ? folderItems(them) : [];
  const often = (...items: MenuItem[]) => (rest ? [] : items);
  const inbox = { label: t("act.inbox"), symbol: "tray", onSelect: () => mail.toInbox(them) };
  return parted(
    [
      ...(all(filed)
        ? []
        : often(
            {
              label: t("act.done"),
              symbol: "checkmark.circle",
              shortcut: key("done", bar),
              onSelect: () => mail.finish(them),
            },
            { label: t("act.later…"), symbol: "clock", shortcut: key("later", bar), onSelect: () => askLater(them) },
          )),
      ...(all(strange)
        ? often({
            label: t("act.welcome"),
            symbol: "checkmark",
            shortcut: bar ? undefined : keyOf("welcome"),
            onSelect: () => mail.welcome(them),
          })
        : all(filed)
          ? often(inbox)
          : all(({ place }) => place !== "inbox")
            ? [inbox]
            : []),
      ...(folders.length ? [{ label: t("act.folder"), symbol: "folder", submenu: folders }] : []),
    ],
    [
      ...(them.some(mail.keeps)
        ? often({
            label: t(pinned ? "act.unpin" : "act.pin"),
            symbol: pinned ? "pin.slash" : "pin",
            shortcut: key("pin", bar),
            onSelect: () => mail.togglePin(them),
          })
        : []),
      ...(all(strange)
        ? []
        : [
            {
              label: t(muted ? "act.unmute" : "act.mute"),
              symbol: muted ? "bell" : "bell.slash",
              onSelect: () => mail.toggleMute(them),
            },
          ]),
      {
        label: t(unread ? "act.read" : "act.unread"),
        symbol: unread ? "envelope.open" : "envelope.badge",
        shortcut: key("read", bar),
        onSelect: () => mail.toggleRead(them),
      },
    ],
    ...(reading ? readingItems(bar, rest) : []),
    [
      // An invitation is one, whoever it is from.
      ...(them.length === 1 && one.kind !== "invitation" && !strange(one) && fromOthers(one)
        ? [
            {
              label: t(mail.byHand(one) ? "act.machine" : "act.person"),
              symbol: "person",
              onSelect: () => mail.sort(one),
            },
          ]
        : []),
      ...(all(fromOthers) ? [{ label: t("act.block"), symbol: "hand.raised", onSelect: () => mail.block(them) }] : []),
      ...(all(({ place }) => place === "spam")
        ? []
        : [{ label: t("act.spam"), symbol: "exclamationmark.octagon", onSelect: () => mail.spam(them) }]),
      ...(all(({ place }) => place === "trash")
        ? []
        : often({
            label: t("act.trash"),
            symbol: "trash",
            destructive: true,
            // Not from the menu bar, or Delete would be taken from whoever types.
            shortcut: bar ? undefined : keyOf("trash"),
            onSelect: () => mail.trash(them),
          })),
    ],
  );
}

/** What only makes sense for the conversation that is open, in groups. */
function readingItems(bar: boolean, rest: boolean): MenuItem[][] {
  const open = mail.conversation();
  if (!open || open.main.outgoing) return [];
  const message = open.main;
  return [
    // The menu bar has these for every letter.
    bar || strange(open.thread) ? [] : writingItems(message),
    [
      ...ownItems(message),
      // That of a newsletter has a button too.
      ...(message.unsubscribe && !(rest && message.kind === "newsletter")
        ? [{ label: t("act.unsubscribe"), symbol: "envelope.open", onSelect: () => unsubscribe(message) }]
        : []),
    ],
  ];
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

/** What is about the letter as it lies there. One that came as a page is shown as it was sent, or by its words alone. */
const ownItems = (message: Message): MenuItem[] => [
  ...(message.page
    ? [
        {
          label: t(laidOut(message) ? "act.words" : "act.original"),
          symbol: "doc.richtext",
          onSelect: () => turn(message),
        },
      ]
    : []),
  { label: t("act.copyText"), symbol: "doc.on.doc", onSelect: () => Clipboard.writeText(message.text) },
  { label: t("act.copyAddress"), symbol: "at", onSelect: () => Clipboard.writeText(message.from.address) },
];

/** What can be done with one letter of a conversation, or only the `rest` of it, beside its buttons. */
export const messageItems = (message: Message, rest = false): MenuItem[] =>
  parted(rest ? [] : writingItems(message), ownItems(message));

/** What can be done with a link in a letter, a picture that can be looked `closer` at, one that is a link, or the letter. */
export function itemsAt(message: Message, link?: string, picture?: Picture, closer?: () => void): MenuItem[] {
  if (!link && !picture) return messageItems(message);
  const links = link
    ? [
        { label: t("link.open"), symbol: "arrow.up.right", onSelect: () => openLink(link, message) },
        { label: t("link.copy"), symbol: "link", onSelect: () => Clipboard.writeText(link.replace(/^mailto:/, "")) },
      ]
    : [];
  if (!picture) return links;
  return [...links, ...(link ? [line] : []), ...pictureItems(picture, link ? undefined : closer)];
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
    /** Keys such as ⌘E are for the letter in hand: not while one is written, or something else lies over it. */
    const none = !them.length || writing() !== null || inSettings() || taken();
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
          { label: t("menu.close"), shortcut: usual("mod+w"), onSelect: () => Menu.perform("close") },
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
          ...pages.flatMap(([page, , opens]): MenuItem[] =>
            page === "folder"
              ? mail.folders().length
                ? [{ label: t("page.folder"), submenu: folderPages() }]
                : []
              : [
                  {
                    label: t(`page.${page}`),
                    checked: mail.page() === page,
                    shortcut: opens && key(opens, true),
                    disabled: away,
                    onSelect: inMain(() => mail.go(page)),
                  },
                ],
          ),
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
          { label: t("menu.larger"), shortcut: usual("mod+plus"), onSelect: () => resizeText(1) },
          { label: t("menu.smaller"), shortcut: usual("mod+minus"), onSelect: () => resizeText(-1) },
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
          { label: t("menu.main"), shortcut: usual("mod+0"), onSelect: showMain },
        ],
      },
      {
        label: t("menu.help"),
        submenu: [{ label: t("menu.source"), onSelect: () => openUrl("https://github.com/songkeys/lihua") }],
      },
    ]);
    Menu.setDockMenu([{ label: t("menu.compose"), disabled: away, onSelect: () => compose() }]);
  });
