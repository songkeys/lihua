import {
  colorScheme,
  computed,
  createMotion,
  effect,
  Image,
  type InputRef,
  type JSX,
  Keyboard,
  keyboardFrame,
  type PressEvent,
  Text,
  untracked,
  View,
  type ViewRef,
  type ViewStyle,
} from "nsh";
import { Input } from "nsh/base";
import { t } from "nsh/i18n";
import { Haptics } from "nsh/mobile";
import night from "../assets/lihua-night.svg";
import day from "../assets/lihua.svg";
import { BLANK, shared } from "../components/Composer";
import { unfold } from "../components/motion";
import { paper } from "../components/Paper";
import { places, pulse } from "../components/Rail";
import { askItems, readable } from "../src/assistants";
import { column, desk, DOCK, small, under } from "../src/desk";
import { bindSearch } from "../src/keys";
import { askLater, buttonFor, laterName, MORE, stand } from "../src/later";
import { answer, compose, foremost, onDesk, takeOut, throwOut } from "../src/letters";
import {
  account,
  accounts,
  agents,
  asking,
  atOffer,
  choosing,
  conversation,
  defers,
  drafts,
  endSearch,
  enter,
  filed,
  find,
  findHere,
  finish,
  folder,
  go,
  inHand,
  inside,
  isAt,
  keeps,
  legible,
  letGo,
  MAIN,
  matches,
  move,
  news,
  onlyAccount,
  type Page,
  page,
  picks,
  query,
  recalled,
  search,
  selected,
  strange,
  block,
  tidied,
  togglePin,
  toInbox,
  trash,
  typing,
  wanted,
  welcome,
  type Where,
} from "../src/mail";
import { folderPages, threadItems } from "../src/menus";
import type { Thread } from "../src/native";
import { signIn, signingIn } from "../src/signin";
import { aloud, many, offline } from "../src/text";
import { newer } from "../src/updates";
import { openSettings } from "../src/windows";
import { glass, inGlass } from "../ui/glass";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { type Items, menuAt } from "../ui/Menu";
import { keys } from "../ui/touch";
import { back, reading, topped } from "./nav";

/** What stands at one of the places: somewhere to go, or something to do with the letter. */
type Act = {
  icon?: IconName;
  picture?: typeof day;
  /** One word under it. */
  word: string;
  /** All of what it does, where that word says too little. */
  label?: string;
  tint?: string;
  /** Whether one is there. */
  on?: boolean;
  /** It keeps its place while there is nothing that it could do. */
  pale?: boolean;
  /** How much is new there, and whether there is something else to be seen. */
  count?: number;
  dot?: boolean;
  /** What the question that it asks hangs from, by name. */
  name?: string;
  run: (e: PressEvent) => void;
};

/** What lies at each place of the dock, for letters to fly there. All that has none of its own is behind the last. */
const homes: Where[][] = [
  ["inbox"],
  ["later"],
  ["done"],
  ["trash"],
  ["pinned", "sent", "drafts", "folder", "spam", "activity"],
];

const at = (one: Page) => page() === one && query() === null;
/** Whoever is there already gets back to the top of it. */
const turn = (to: Page) => () => (at(to) ? topped.update((n) => n + 1) : go(to));

/** Over the dock, for a menu that would else lie on what it was opened with. */
const over = ({ pagePosition: { x } }: PressEvent) => ({ x, y: desk().height - under() - DOCK - 4 });
/** The same beside one that stands on end. */
const next = ({ pagePosition: { y } }: PressEvent) => ({
  x: desk().width - LINE - DOCK - 4,
  y,
  side: "left" as const,
});

/** Where one can go, as long as one is in the list. */
const pages = (): Act[] => [
  { icon: "inbox", word: t("page.inbox"), on: at("inbox"), count: news(), run: turn("inbox") },
  { icon: "alarm-clock", word: t("act.later"), label: t("page.later"), on: at("later"), run: turn("later") },
  { icon: "circle-check", word: t("page.done"), on: at("done"), run: turn("done") },
  { icon: "search", word: t("search"), run: find },
  {
    picture: colorScheme() === "dark" ? night : day,
    word: t("more"),
    on: query() === null && !["inbox", "later", "done"].includes(page()),
    dot: Boolean(asking().length || tidied().length || newer() || troubled()),
    run: (e) => menuAt(over(e), elsewhere()),
  },
];

/** A mailbox that only the user can help. */
const troubled = () => accounts().find(({ error }) => error && !offline(error));

/** What is behind the cat: the other places, whose mail is shown, and the settings. */
function elsewhere(): Items {
  const to = (one: Page, icon: IconName) => ({
    label: t(`page.${one}`),
    tile: t(`page.${one}`),
    icon,
    checked: at(one),
    onSelect: () => go(one),
  });
  return [
    [
      to("pinned", "pin"),
      to("sent", "send"),
      to("drafts", "file-pen"),
      {
        label: t("page.folder"),
        icon: "folder",
        aside: at("folder") ? (folder() ?? undefined) : undefined,
        leads: folderPages,
      },
      to("trash", "trash-2"),
      to("spam", "octagon-alert"),
    ],
    agents().length
      ? [
          {
            label: t("agents"),
            icon: "bot",
            aside: asking().length ? many(asking().length) : undefined,
            checked: at("activity"),
            onSelect: () => go("activity"),
          },
        ]
      : [],
    accounts().length > 1
      ? [
          {
            label: t("accounts.all"),
            icon: "mail",
            checked: !account(),
            onSelect: () => account() && onlyAccount(account()),
          },
          ...accounts().map(({ id, label, color }) => ({
            label,
            dot: `bg-account-${color + 1}`,
            checked: account() === id,
            onSelect: () => account() !== id && onlyAccount(id),
          })),
        ]
      : [],
    [
      { label: t("account.add…"), icon: "plus", onSelect: () => signIn() },
      { label: t("settings"), icon: "settings", onSelect: () => openSettings(troubled() ? "accounts" : undefined) },
    ],
  ];
}

/** Whether there are letters in hand, and all of them are so. */
const all = (are: (one: Thread) => boolean) => inHand().length > 0 && inHand().every(are);
/** What lies there by itself and goes out: there is nothing to do with that but to throw it away. */
const draft = () => (conversation() ? undefined : drafts().find(({ id }) => id === selected()));

/** Whether all letters in hand are pinned. */
const pinned = () => all((one) => one.pinned);

/**
 * What can be done with the letter that is open, or with those that were picked. The first is the way back from it, and
 * where the list is beside it, what else is often done with a letter.
 */
function acts(): Act[] {
  const none = !inHand().length;
  const first = (): Act => {
    if (choosing()) return { icon: "x", word: t("cancel"), run: letGo };
    if (small()) return { icon: "chevron-left", word: t("back"), run: back };
    return {
      icon: pinned() ? "pinned" : "pin",
      word: t(pinned() ? "act.unpin" : "act.pin"),
      tint: pinned() ? "tint-pin" : undefined,
      pale: !inHand().some(keeps),
      run: () => togglePin(),
    };
  };
  return [
    first(),
    all(strange)
      ? { icon: "ban", word: t("screener.block"), run: () => block() }
      : {
          icon: "alarm-clock",
          word: t("act.later"),
          label: t(laterName(inHand())),
          pale: none || !defers(inHand()),
          name: buttonFor(inHand()),
          run: () => askLater(),
        },
    all(strange)
      ? { icon: "user-round-check", word: t("screener.welcome"), tint: "tint-primary", run: () => welcome() }
      : all(filed)
        ? { icon: "inbox", word: t("page.inbox"), label: t("act.inbox"), run: () => toInbox() }
        : { icon: "check", word: t("act.done"), tint: "tint-done", pale: none, run: () => finish() },
    {
      icon: "trash-2",
      word: t("act.trash"),
      pale: draft() ? false : none || all(({ place }) => place === "trash"),
      run: () => (draft() ? throwOut(draft()!) : trash()),
    },
    {
      icon: "ellipsis",
      word: t("more"),
      label: t("act.more"),
      pale: none,
      name: MORE,
      run: (e) => menuAt(column() ? next(e) : over(e), rest()),
    },
  ];
}

/** What is done less often. */
function rest(): Items {
  const reading = picks().length ? undefined : MAIN;
  const [place, state, ...others] = threadItems(inHand(), { reading, rest: true, at: MORE });
  return [
    small() && inHand().some(keeps)
      ? [
          {
            label: t(pinned() ? "act.unpin" : "act.pin"),
            tile: t(pinned() ? "act.unpin" : "act.pin"),
            icon: pinned() ? "pin-off" : "pin",
            onSelect: () => togglePin(),
          },
        ]
      : [],
    place,
    state,
    picks().length || !legible() ? [] : [{ label: t("find.menu"), icon: "text-search", onSelect: findHere }],
    ...others,
    ...(readable(inHand()) ? askItems(inHand()) : []),
  ];
}

const seeking = () => query() !== null;
/** Over the keyboard while one types there. With less than 12 between a field and that, NSH moves the whole page up. */
const foot = () => Math.max(column()?.foot ?? under(), typing() ? keyboardFrame().height + 12 : 0);

/** How far from the edge the clock of a folding phone is, and a dock that stands on end in line with it. */
const LINE = 21;
/** How high one is where there is room for it. */
const ON_END = 5 * 58 + 12 + 10 + DOCK;
const onEnd = ({ side, height }: NonNullable<ReturnType<typeof column>>): ViewStyle => ({
  [side]: LINE,
  width: DOCK,
  height: Math.min(ON_END, height),
  bottom: foot(),
});

/**
 * At the foot of a phone, or at the side of one that folds, in reach of the thumb. It has five places that never move:
 * where one can go, and as soon as a letter is open what becomes of it, which has the place where that is found again.
 * Beside it lies paper to write on.
 */
export function Dock() {
  /** Whoever looks for something in the open letter does that alone. */
  const busy = () => (reading() && !inside()) || choosing();
  const width = () => Math.min(desk().width - 32, 420);
  const Looks = () => (
    <If when={seeking()}>
      <Layer seen={!busy()}>
        <Field seen={!busy()} />
      </Layer>
    </If>
  );
  return (
    <>
      <Stand
        upright={column() !== null}
        style={column() ? onEnd(column()!) : { left: (desk().width - width()) / 2, width: width(), bottom: foot() }}
      >
        <Capsule seen={!column() || !seeking() || busy()}>
          <Row upright={column() !== null} seen={!busy() && !seeking()} of={pages} homes />
          <Row upright={column() !== null} seen={busy()} of={acts} />
          <If when={!column()}>
            <Looks />
          </If>
        </Capsule>
        <If when={seeking() && !busy()} else={reading() ? <Reply seen={!choosing()} /> : <Pen seen={!choosing()} />}>
          <Shut />
        </If>
        <If when={choosing()}>
          <Count />
        </If>
      </Stand>
      {/* One that stands on end has no room to write in. That is beside its foot. */}
      <If when={column() && seeking()}>
        <Stand seen={!busy()} style={{ left: desk().room.left + 4, width: desk().room.width - 8, bottom: foot() }}>
          <Capsule>
            <Looks />
          </Capsule>
        </Stand>
      </If>
    </>
  );
}

/** The same on a tablet, in reach of both thumbs: where one can go under the list, and what becomes of a letter under that. */
export function Docks() {
  const open = () => choosing() || inHand().length > 0 || draft() !== undefined;
  const seen = () => open() && !onDesk() && !signingIn() && (page() !== "activity" || seeking());
  return (
    <>
      <Stand style={{ left: 12, width: Math.min(desk().list.width - 16, 420), bottom: foot() }}>
        <Capsule>
          <Row seen={!seeking()} of={pages} homes />
          <If when={seeking()}>
            <Layer seen>
              <Field seen />
            </Layer>
          </If>
        </Capsule>
        <If when={seeking()} else={<Pen seen />}>
          <Shut />
        </If>
      </Stand>
      <Stand
        upright={column() !== null}
        seen={seen()}
        style={
          column() ? onEnd(column()!) : { right: 16, width: Math.min(ACTS, desk().room.width - 8), bottom: under() }
        }
      >
        <Capsule>
          <Row upright={column() !== null} seen of={acts} />
        </Capsule>
        <Reply seen={!choosing()} />
        <If when={choosing()}>
          <Count />
        </If>
      </Stand>
    </>
  );
}

/** How wide the dock under a letter is, where there is room for more than that. */
const ACTS = 376;

const Stand = (props: { seen?: boolean; upright?: boolean; style: ViewStyle; children: JSX.Element }) => (
  <View
    class={`absolute z-10 gap-2.5 transition-opacity duration-180 ${props.upright ? "flex-col" : "flex-row"} ${props.seen === false ? "pointer-events-none opacity-0" : ""}`}
    disabled={props.seen === false}
    accessibilityElementsHidden={props.seen === false}
    style={{ height: DOCK, ...props.style }}
  >
    {props.children}
  </View>
);

const Capsule = (props: { seen?: boolean; children: JSX.Element }) => (
  <View
    class={`flex-1 rounded-full transition-opacity duration-180 ${glass} ${props.seen === false ? "pointer-events-none opacity-0" : ""}`}
    style={inGlass()}
  >
    {props.children}
  </View>
);

/** One of the things that take turns there. */
const Layer = (props: { seen: boolean; upright?: boolean; role?: "tablist" | "toolbar"; children?: JSX.Element }) => (
  <View
    role={props.role}
    class={`absolute inset-0 transition-opacity duration-180 ${props.upright ? "flex-col py-1.5" : "flex-row px-1.5"} ${props.seen ? "" : "pointer-events-none opacity-0"}`}
    disabled={!props.seen}
    accessibilityElementsHidden={!props.seen}
  >
    {props.children}
  </View>
);

function Row(props: { seen: boolean; upright?: boolean; of: () => Act[]; homes?: boolean }) {
  /** What fades away stays what it was. */
  const acts = computed<Act[]>((last) => (props.seen || !last ? props.of() : last));
  return (
    <Layer seen={props.seen} upright={props.upright} role={props.homes ? "tablist" : "toolbar"}>
      <Each of={homes}>{(there, index) => <Slot act={acts()[index()]} place={there()} home={props.homes} />}</Each>
    </Layer>
  );
}

function Slot(props: { act: Act; place: Where[]; home?: boolean }) {
  const act = () => props.act;
  const place = untracked(() => props.place);
  let view!: ViewRef;
  effect(() => {
    if (act().name) stand(act().name!, view);
  });
  const tint = () => (act().on ? "tint-primary" : (act().tint ?? "tint-foreground"));
  return (
    <View
      ref={(it) => {
        view = it;
        if (props.home) for (const one of place) places.set(one, it);
      }}
      role={props.home ? "tab" : "button"}
      accessibilityLabel={aloud(act().label ?? act().word, act().count && t("tab.unread", { count: act().count! }))}
      accessibilityState={{ selected: act().on }}
      disabled={act().pale}
      onPress={(e) => {
        void Haptics.selection();
        act().run(e);
      }}
      class={`flex-1 items-center justify-center gap-[3px] rounded-full transition-[opacity,transform] duration-140 active:scale-[0.92] active:opacity-60 ${act().pale ? "opacity-35" : ""}`}
      style={pulse(...place)}
    >
      <View class="h-[23px] items-center justify-center">
        <If when={act().picture} else={<Icon name={act().icon!} class={`size-[21px] ${tint()}`} />}>
          {(picture) => <Image src={picture()} class="size-[27px]" />}
        </If>
        <If when={act().count}>
          {(count) => (
            <View class="absolute -top-1 left-[13px] h-[17px] min-w-[17px] items-center justify-center rounded-full bg-primary px-1">
              <Text
                maxFontSizeMultiplier={1}
                class="text-[11px]/[14px] font-semibold text-primary-foreground"
                style={{ fontVariant: ["tabular-nums"] }}
              >
                {many(count())}
              </Text>
            </View>
          )}
        </If>
        <If when={act().dot}>
          <View class="absolute top-0 -right-1 size-2 rounded-full bg-primary" />
        </If>
      </View>
      <Text
        maxFontSizeMultiplier={1.2}
        adjustsFontSizeToFit
        class={`line-clamp-1 max-w-full text-[10.5px]/[13px] font-medium ${act().on ? "text-primary" : "text-foreground"}`}
      >
        {act().word}
      </Text>
    </View>
  );
}

const Round = (props: {
  class: string;
  style?: ViewStyle;
  /** What it opens into. */
  into?: string;
  label: string;
  onPress: () => void;
  children: JSX.Element;
}) => (
  <View
    sharedElement={props.into && shared(props.into)}
    sharedTransition={unfold}
    sharedResize="clip"
    role="button"
    accessibilityLabel={props.label}
    onPress={() => {
      void Haptics.selection();
      props.onPress();
    }}
    class={`items-center justify-center rounded-full transition-transform duration-140 active:scale-[0.92] ${props.class}`}
    style={{ width: DOCK, height: DOCK, ...props.style }}
  >
    {props.children}
  </View>
);

/** Puts away what was looked for. */
const Shut = () => (
  <Round class={glass} style={inGlass()} label={t("close")} onPress={endSearch}>
    <Icon name="x" class="size-[22px] tint-foreground" />
  </Round>
);

/** How many are picked, in the place of the paper: the title that says so may be out of sight. */
function Count() {
  const { opacity } = createMotion({ enter: "fadeIn", duration: 180 });
  return (
    <View
      class={`pointer-events-none absolute right-0 bottom-0 items-center justify-center rounded-full ${glass}`}
      style={{ width: DOCK, height: DOCK, opacity, ...inGlass() }}
      accessibilityElementsHidden
    >
      <Text
        maxFontSizeMultiplier={1.2}
        class="text-xl font-semibold text-primary"
        style={{ fontVariant: ["tabular-nums"] }}
      >
        {many(picks().length)}
      </Text>
    </View>
  );
}

/** Blue paper, to write on. */
const Blue = (props: {
  seen: boolean;
  idle?: boolean;
  into?: string;
  icon: IconName;
  label: string;
  onPress: () => void;
}) => (
  <View
    class={`transition-opacity duration-180 ${props.seen ? (props.idle ? "pointer-events-none opacity-40" : "") : "pointer-events-none opacity-0"}`}
    disabled={!props.seen || props.idle}
    accessibilityElementsHidden={!props.seen}
  >
    <Round
      class={`${paper.blue} shadow-md ring-1 ring-blue-line`}
      into={props.into}
      label={props.label}
      onPress={props.onPress}
    >
      <View sharedElement={props.into && shared(`${props.into} word`)} sharedTransition={unfold}>
        <Icon name={props.icon} class="size-[22px] tint-blue-ink" />
      </View>
    </Round>
  </View>
);

/** For a new letter. On a tablet it opens into the page, and is gone from there for as long as that lies on the desk. */
const Pen = (props: { seen: boolean }) => (
  <View style={{ width: DOCK, height: DOCK }}>
    <If when={small() || !onDesk()}>
      <Blue
        seen={props.seen}
        into={small() ? undefined : BLANK}
        icon="square-pen"
        label={t("compose")}
        onPress={() => compose()}
      />
    </If>
  </View>
);

/** To answer the one that is open. */
function Reply(props: { seen: boolean }) {
  const thread = () => conversation()?.thread;
  const state = () => thread() && foremost(thread()!.id)?.state;
  const waits = () => state() === "waiting";
  return (
    <Blue
      seen={props.seen}
      // Whoever was not let in yet gets no answer.
      idle={!draft() && (!thread() || strange(thread()!))}
      icon={waits() ? "bot" : state() === "editing" ? "file-pen" : "reply"}
      label={t(waits() ? "draft.look" : "act.reply")}
      onPress={() => (waits() ? takeOut(MAIN) : answer(MAIN, false))}
    />
  );
}

/** Where one writes what is looked for. What is found is over it. */
function Field(props: { seen: boolean }) {
  let input!: InputRef;
  effect(() => {
    recalled();
    // What was chosen takes the place of what an input method is still at.
    queueMicrotask(() => input.commitComposition());
    // Whoever was led here looks at what was found. The keys are for what is still to be written.
    if (untracked(() => props.seen && (typing() || !wanted()))) input.focus();
  });
  const clear = () => {
    search("");
    input.commitComposition();
    input.focus();
  };
  const onKeyPress = bindSearch();
  return (
    <View class="flex-1 flex-row items-center pr-1">
      <View onPress={() => input.focus()} accessible={false} class="h-full justify-center pr-2.5 pl-3.5">
        <Icon name="search" class="size-[19px]" />
      </View>
      <Input
        ref={(it: InputRef) => (input = it)}
        value={query() ?? ""}
        onChange={(e) => search(e.value)}
        onKeyPress={onKeyPress}
        {...keys.search}
        submitBehavior="submit"
        // It goes on to the next place in the open letter, or takes what the arrow keys are at. Any letters that were
        // found are there already.
        onSubmit={() => (inside() || atOffer() ? void enter() : Keyboard.dismiss())}
        onFocus={() => typing.set(true)}
        onBlur={() => typing.set(false)}
        accessibilityLabel={t(inside() ? "find" : "search")}
        placeholder={t(inside() ? "find" : "search.placeholder")}
        class="h-full min-w-0 flex-1 text-[17px] text-foreground caret-primary placeholder:text-muted-foreground"
      />
      <If when={query()}>
        <If when={inside() && small()} else={<Clear onPress={clear} />}>
          <Places />
        </If>
      </If>
    </View>
  );
}

const Clear = (props: { onPress: () => void }) => (
  <View
    role="button"
    accessibilityLabel={t("search.clear")}
    onPress={props.onPress}
    class="size-10 items-center justify-center"
  >
    <View class="size-[18px] items-center justify-center rounded-full bg-muted-foreground">
      <Icon name="x" class="size-3 tint-background" />
    </View>
  </View>
);

/** At which place in the open letter one is, and the way to the one before and after it. */
function Places() {
  const count = () => matches().length;
  const at = () => matches().findIndex(isAt) + 1;
  const Go = (props: { by: number; icon: IconName; label: string }) => (
    <View
      role="button"
      accessibilityLabel={props.label}
      disabled={!count()}
      onPress={() => move(props.by)}
      class="h-11 w-9 items-center justify-center rounded-full active:opacity-50 disabled:opacity-35"
    >
      <Icon name={props.icon} class="size-5 tint-foreground" />
    </View>
  );
  return (
    <View class="-ml-2 flex-row items-center">
      <Text maxFontSizeMultiplier={1.2} class="text-sm text-muted-foreground" style={{ fontVariant: ["tabular-nums"] }}>
        {count() ? t("find.at", { at: at() || 1, count: count() }) : t("find.none")}
      </Text>
      <Go by={-1} icon="chevron-up" label={t("find.before")} />
      <Go by={1} icon="chevron-down" label={t("find.after")} />
    </View>
  );
}
