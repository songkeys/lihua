// What can be done with letters and what is in them, for every menu there is, and the menu bar.
import { cleanup, Clipboard, effect, keymap, openUrl, platform } from "nsh";
import { Menu, type MenuItem } from "nsh/desktop";
import { t } from "nsh/i18n";
import { type Item, type Items, menuOpen } from "../ui/Menu";
import { touch } from "../ui/touch";
import { askItems, readable } from "./assistants";
import { pages } from "./commands";
import { askFolder, askName, askNew, drop } from "./folders";
import { askLater, laterName } from "./later";
import { answer, compose, forward, intoWindow, toAnswer, writing } from "./letters";
import { linkTo } from "./links";
import * as mail from "./mail";
import { defers, filed, fromOthers, MAIN, openApart, type Spot, strange } from "./mail";
import type { Message, Thread } from "./native";
import { type Picture, pictureItems, taken } from "./pictures";
import { resizeText } from "./prefs";
import { askPrint, print, printItems } from "./print";
import { copyLink, laidOut, leavable, openLink, turn, unsubscribe } from "./reader";
import { choosing, keyOf, keysOf, type Shortcut } from "./shortcuts";
import { many } from "./text";
import { offer, renews, SOURCE } from "./updates";
import { inSettings, openSettings, paletteOpen, showMain } from "./windows";

/** Names the key of a command: in the menu bar, where it also works from, only the one that always does. */
const key = (what: Shortcut, bar: boolean) => (bar ? usual(keysOf(what)[0]) : keyOf(what));
/** The menu bar comes before the window, so it has no keys while one is chosen there, or while a menu is open. */
const usual = (key: string | null) => (choosing() || menuOpen() ? undefined : (key ?? undefined));

/** For what the main window shows, which may lie behind another one or be closed. */
const inMain = (show: () => void) => () => {
  show();
  showMain();
};

/** The user's folders, to turn to one of them, each with how many letters are not read yet, and a way to another one. */
export const folderPages = (): Items => [
  mail.folders().map((name) => {
    const count = mail.counts().folders[name];
    return {
      label: name,
      icon: "folder",
      aside: count ? many(count) : undefined,
      checked: mail.folder() === name,
      onSelect: inMain(() => mail.go("folder", name)),
    };
  }),
  [{ label: t("folder.new…"), icon: "folder-plus", onSelect: inMain(askNew) }],
];

/** What can be done to the folder on show. */
export const folderItems = (): Items => [
  [
    { label: t("folder.rename…"), icon: "folder-pen", onSelect: askName },
    { label: t("folder.delete…"), icon: "trash-2", destructive: true, onSelect: () => void drop() },
  ],
];

/**
 * Everything that can be done to threads, from the menu `bar` or under the pointer. Where one is `reading` them it is only
 * the `rest`, since what is done most often has a button there. What is asked for that hangs from what is `at` that name.
 */
export function threadItems(
  them: Thread[],
  { reading, bar = false, rest = false, at }: { reading?: Spot; bar?: boolean; rest?: boolean; at?: string } = {},
): Items {
  const all = (are: (one: Thread) => unknown) => them.length > 0 && them.every(are);
  const [one] = them;
  const [pinned, muted] = [all((one) => one.pinned), all((one) => one.muted)];
  const unread = them.some((one) => one.unread);
  const often = (...items: Item[]) => (rest ? [] : items);
  const inbox: Item = { label: t("act.inbox"), icon: "inbox", onSelect: () => mail.toInbox(them) };
  const done = { label: t("act.done"), tile: t("act.done"), icon: "check", onSelect: () => mail.finish(them) } as const;
  const later = {
    label: t(`${laterName(them)}…`),
    tile: t("act.later"),
    icon: "alarm-clock",
    onSelect: () => askLater(them, at, reading?.window),
  } as const;
  return [
    [
      ...(all(filed) ? [] : often({ ...done, shortcut: key("done", bar) })),
      ...(defers(them) ? often({ ...later, shortcut: key("later", bar) }) : []),
      ...(all(strange)
        ? often({
            label: t("act.welcome"),
            icon: "user-round-check",
            shortcut: bar ? undefined : keyOf("welcome"),
            onSelect: () => mail.welcome(them),
          })
        : all(filed)
          ? often(inbox)
          : all(({ place }) => place !== "inbox")
            ? [inbox]
            : []),
      ...(all((one) => !strange(one))
        ? [
            {
              label: t("act.folder…"),
              icon: "folder",
              shortcut: key("folder", bar),
              onSelect: () => askFolder(them, at, reading?.window),
            } as const,
          ]
        : []),
    ],
    [
      ...(them.some(mail.keeps)
        ? often({
            label: t(pinned ? "act.unpin" : "act.pin"),
            tile: t(pinned ? "act.unpin" : "act.pin"),
            icon: pinned ? "pin-off" : "pin",
            shortcut: key("pin", bar),
            onSelect: () => mail.togglePin(them),
          })
        : []),
      ...(all(strange)
        ? []
        : [
            {
              label: t(muted ? "act.unmute" : "act.mute"),
              icon: muted ? "bell" : "bell-off",
              onSelect: () => mail.toggleMute(them),
            } as const,
          ]),
      {
        label: t(unread ? "act.read" : "act.unread"),
        tile: t(unread ? "read" : "unread"),
        icon: unread ? "mail-open" : "mail",
        shortcut: key("read", bar),
        onSelect: () => mail.toggleRead(them),
      },
      // The menu bar has that for whatever lies open.
      ...(touch || bar || them.length !== 1 || (reading && reading !== MAIN)
        ? []
        : [
            {
              label: t("act.window"),
              icon: "external-link",
              shortcut: keyOf("window"),
              onSelect: () => (reading ? intoWindow(reading)?.() : openApart(one.id)),
            } as const,
          ]),
    ],
    ...(reading ? readingItems(reading, bar, rest) : []),
    [
      ...(them.length === 1 && mail.keeps(one) ? priorityItems(one) : []),
      // An invitation is one, whoever it is from.
      ...(them.length === 1 && one.kind !== "invitation" && !strange(one) && fromOthers(one)
        ? [
            {
              label: t(mail.byHand(one) ? "act.machine" : "act.person"),
              icon: mail.byHand(one) ? "cpu" : "user-round",
              onSelect: () => mail.sort(one),
            } as const,
          ]
        : []),
      ...(all(fromOthers) ? [{ label: t("act.block"), icon: "ban", onSelect: () => mail.block(them) } as const] : []),
      ...(them.length === 1 ? blockAllItems(one) : []),
      ...(all(({ place }) => place === "spam")
        ? []
        : [{ label: t("act.spam"), icon: "octagon-alert", onSelect: () => mail.spam(them) } as const]),
      ...(all(({ place }) => place === "trash")
        ? []
        : often({
            label: t("act.trash"),
            tile: t("act.trash"),
            icon: "trash-2",
            // Not from the menu bar, or Delete would be taken from whoever types.
            shortcut: bar ? undefined : keyOf("trash"),
            onSelect: () => mail.trash(them),
          })),
    ],
  ];
}

/** Who wrote in it may come before all others already, and else it is the last one that can. */
function priorityItems(one: Thread): Item[] {
  const { address, priority } = one;
  if (priority)
    return [{ label: t("act.deprioritize"), icon: "star-off", onSelect: () => mail.prioritize(priority, false) }];
  if (!mail.fromOthers(one)) return [];
  return [{ label: t("act.prioritize"), icon: "user-round-star", onSelect: () => mail.prioritize(address) }];
}

/** With whoever wrote it goes everybody else who writes from there, now and later. */
function blockAllItems(one: Thread): Item[] {
  const domain = mail.blockable(one);
  if (!domain) return [];
  const block = () => mail.block([one], `@${domain}`);
  return [{ label: t("act.block.all", { domain }), icon: "shield-ban", onSelect: block }];
}

/** What only makes sense for the conversation that is open there. */
function readingItems(at: Spot, bar: boolean, rest: boolean): Items {
  const open = at.open();
  if (!open) return [];
  const message = open.main;
  return [
    // The menu bar has these for every letter.
    bar || strange(open.thread) ? [] : writingItems(at, message, toAnswer(open)),
    [
      ...ownItems(message),
      ...(message.unsubscribe && !(rest && leavable(message))
        ? [{ label: t("act.unsubscribe"), icon: "mail-x", onSelect: () => unsubscribe(message) } as const]
        : []),
    ],
    bar ? [] : printItems(at),
  ];
}

/** Another letter than the one that goes on may be what an answer goes `to`. */
const writingItems = (at: Spot, message: Message, to = message): Item[] => [
  // Whoever was not let in yet gets no answer.
  ...(strange(at.open()!.thread)
    ? []
    : ([
        { label: t("act.reply"), tile: t("act.reply"), icon: "reply", onSelect: () => answer(at, false, to) },
        {
          label: t("act.replyAll"),
          tile: t("act.replyAll"),
          icon: "reply-all",
          onSelect: () => answer(at, true, to),
        },
      ] as const)),
  {
    label: t("act.forward"),
    tile: t("act.forward.word"),
    icon: "forward",
    onSelect: () => forward(at, message),
  },
];

/** What is about the letter as it lies there. One that came as a page is shown as it was sent, or by its words alone. */
const ownItems = (message: Message): Item[] => [
  ...(message.page
    ? [
        {
          label: t(laidOut(message) ? "act.words" : "act.original"),
          icon: "newspaper",
          onSelect: () => turn(message),
        } as const,
      ]
    : []),
  { label: t("act.copyText"), icon: "copy", onSelect: () => Clipboard.writeText(message.text) },
  { label: t("act.copyAddress"), icon: "at-sign", onSelect: () => Clipboard.writeText(message.from.address) },
  { label: t("act.copyLink"), icon: "link", onSelect: () => Clipboard.writeText(linkTo(message.threadId)) },
];

/** What can be done with one letter of a conversation, or only the `rest` of it, beside its buttons. */
export const messageItems = (at: Spot, message: Message, rest = false): Items => [
  rest ? [] : writingItems(at, message),
  [...ownItems(message), { label: t("print…"), icon: "printer", onSelect: () => print(at, [message]) }],
];

/** What can be done with a link in a letter, a picture that can be looked `closer` at, one that is a link, or the letter. */
export function itemsAt(at: Spot, message: Message, link?: string, picture?: Picture, closer?: () => void): Items {
  if (!link && !picture) return messageItems(at, message);
  return [
    link
      ? [
          { label: t("link.open"), icon: "external-link", onSelect: () => openLink(link, message) },
          { label: t("link.copy"), icon: "link", onSelect: () => copyLink(link) },
        ]
      : [],
    ...(picture ? pictureItems(picture, link ? undefined : closer) : []),
  ];
}

const line = { type: "separator" } as const;
/** Items as the system's own menus have them: in words, with what is at their end behind those. */
const inWords = (items: Items, disabled = false): MenuItem[] =>
  items
    .filter((group) => group.length)
    .flatMap((group, at) => [
      ...(at ? [line] : []),
      ...group.map(({ label, aside, shortcut, checked, onSelect }) => ({
        label: aside ? `${label}　${aside}` : label,
        shortcut,
        checked,
        disabled,
        onSelect,
      })),
    ]);

/** What a Mac does with the app itself. Elsewhere the key to quit would be the one that closes a window, whichever that is. */
const macItems: MenuItem[] = [
  line,
  { role: "hide" },
  { role: "hideOthers" },
  { role: "showAll" },
  line,
  { role: "quit" },
];

const windowMenu = (): MenuItem => ({
  label: t("menu.window"),
  submenu: [
    { role: "minimize" },
    { role: "zoom" },
    line,
    { label: t("menu.main"), shortcut: usual("mod+0"), onSelect: showMain },
  ],
});

/** The keys of a menu bar that does not hear them itself. */
const listen = (items: readonly (MenuItem | null | undefined | false)[]): void =>
  items.forEach((item) => {
    if (!item || "type" in item) return;
    if (item.submenu) listen(item.submenu);
    else if (item.shortcut && item.onSelect && !item.disabled)
      cleanup(keymap.bind(item.shortcut, item.onSelect, { when: "always" }));
  });

/**
 * The menu bar follows the language and what is open. An iPad has one too, where the system puts in itself what can be
 * done with a window. Android has none, but on a tablet with a keyboard its keys work all the same.
 */
export const menuBar = () =>
  effect(() => {
    /** What the user has before them. In a window with nothing but what they write, or the settings, that is no letter. */
    const at = mail.facing();
    const reading = at ?? MAIN;
    const them = at ? mail.inHand(at) : [];
    const letter = at ? writing(at) : null;
    const away = !mail.mailbox() || mail.closing();
    /** Keys such as ⌘E are for the letter in hand: not while one is written, or something else lies over it. */
    const none = away || !them.length || letter !== null || inSettings() || taken(reading.window);
    const nobody = none || them.every(strange);
    const apart = at && !mail.closing() ? intoWindow(at) : null;
    /** An answer that is being written can still be made one to all. */
    const answering = !inSettings() && letter?.kind() === "reply" && letter.place() === "beside";
    const bar: MenuItem[] = [
      {
        label: "Lihua",
        submenu: [
          { role: "about" },
          ...(renews ? [{ label: offer().label, disabled: mail.closing(), onSelect: offer().run }] : []),
          line,
          {
            label: t("settings…"),
            shortcut: key("settings", true),
            disabled: mail.closing(),
            onSelect: () => openSettings(),
          },
          ...(platform.os === "macos" ? macItems : []),
        ],
      },
      {
        label: t("menu.file"),
        submenu: [
          { label: t("menu.compose"), shortcut: key("compose", true), disabled: away, onSelect: () => compose() },
          {
            label: t("menu.fetch"),
            shortcut: key("fetch", true),
            disabled: away || mail.mailbox() !== "own",
            onSelect: mail.fetchMail,
          },
          line,
          ...(touch
            ? []
            : [
                {
                  label: t("act.window"),
                  shortcut: key("window", true),
                  disabled: !apart,
                  onSelect: () => apart!(),
                },
              ]),
          {
            label: t("print…"),
            shortcut: key("print", true),
            disabled: none || !printItems(reading).length,
            onSelect: () => askPrint(reading),
          },
          ...(touch
            ? []
            : [
                // Not by its role: the menu with that is where the system lists the windows.
                { label: t("menu.close"), shortcut: usual("mod+w"), onSelect: () => Menu.perform("close") },
              ]),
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
          ...pages.map(([page, , opens]): MenuItem =>
            page === "folder"
              ? { label: t("page.folder"), disabled: away, submenu: inWords(folderPages()) }
              : {
                  label: t(`page.${page}`),
                  checked: mail.page() === page,
                  shortcut: opens && key(opens, true),
                  disabled: away,
                  onSelect: inMain(() => mail.go(page)),
                },
          ),
          line,
          {
            label: t("search"),
            shortcut: key("search", true),
            disabled: away,
            onSelect: inMain(mail.find),
          },
          { label: t("find.menu"), disabled: away || !mail.legible(), onSelect: inMain(mail.findHere) },
          {
            label: t("palette"),
            shortcut: key("palette", true),
            disabled: away,
            onSelect: inMain(() => paletteOpen.update((open) => !open)),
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
          {
            label: t("act.reply"),
            shortcut: key("reply", true),
            disabled: nobody,
            onSelect: () => answer(reading, false),
          },
          {
            label: t("act.replyAll"),
            shortcut: key("replyAll", true),
            disabled: nobody && !answering,
            onSelect: () => answer(reading, true),
          },
          { label: t("act.forward"), shortcut: key("forward", true), disabled: none, onSelect: () => forward(reading) },
          line,
          ...inWords(threadItems(them, { reading, bar: true }), none),
          ...(readable(them) ? [line, { label: t("ask"), disabled: none, submenu: inWords(askItems(them)) }] : []),
        ],
      },
      ...(touch ? [] : [windowMenu()]),
      {
        label: t("menu.help"),
        submenu: [
          { label: t("menu.source"), onSelect: () => openUrl(SOURCE) },
          { label: t("menu.report"), onSelect: () => openUrl(`${SOURCE}/issues`) },
        ],
      },
    ];
    if (platform.os === "android") return listen(bar);
    Menu.setApplicationMenu(bar);
    Menu.setDockMenu([{ label: t("menu.compose"), disabled: away, onSelect: () => compose() }]);
  });
