// Menus in the look of the app's other panels: what can be done, from a button or under the pointer.
import {
  cleanup,
  computed,
  effect,
  Image,
  type JSX,
  keymap,
  Overlay,
  type Point,
  type PressEvent,
  signal,
  Text,
  untracked,
  View,
  type ViewRef,
} from "nsh";
import { Menu, MenuItem, MenuSeparator, Submenu } from "nsh/base";
import { Haptics } from "nsh/mobile";
import { small } from "../src/desk";
import { aloud } from "../src/text";
import { card } from "./below";
import { Icon } from "./Icon";
import type { IconName } from "./icons";
import { keys } from "./Key";
import { rowText, touch } from "./touch";

export type Item = {
  label: string;
  icon?: IconName;
  /** The colour of an account, in the place of an icon. */
  dot?: string;
  /** An app's own icon there, a PNG as base 64. */
  picture?: string;
  /** One word for it, as it stands with others in a row over the rest, where menus are pressed with a finger. */
  tile?: string;
  /** What else there is to know, at the end of the line. */
  aside?: string;
  shortcut?: string;
  /** Whether it is the one of its group that is chosen now. */
  checked?: boolean;
  destructive?: boolean;
  onSelect?: () => void;
  /** What it leads to instead of doing something itself: these take the place of the others in a menu from below. */
  leads?: () => Items;
};
/** In groups, with a line between those that have any. */
export type Items = Item[][];

/** It hangs from what it belongs to, or comes up from below where there is only room for one thing. */
const look = () => (small() ? ({ presentation: "sheet", ...card() } as const) : hangs);
const hangs = {
  presentation: "popover",
  margin: 8,
  popupClass: `min-w-52 max-w-[340px] ${touch ? "rounded-[24px]" : "rounded-[16px]"} bg-popover-solid p-1.5 shadow-2xl ring-1 ring-input transition-[opacity,transform] duration-140 ease-out`,
  popupStartingClass: "opacity-0 scale-[0.98]",
  popupEndingClass: "opacity-0 duration-100",
} as const;

/** The menu that is open: the button it belongs to, or what was asked for under the pointer. There is one at a time. */
const current = signal<object | null>(null);
export const menuOpen = () => current() !== null;
export const closeMenu = () => current.set(null);

/** Whether that is the one that `of` finds in it. One whose place is gone is closed. */
function following(of: () => boolean) {
  cleanup(() => untracked(of) && closeMenu());
  return of;
}

/** Lies over the window while a menu is open: as with those of the system, the press that closes it does nothing else. */
const Veil = () => <Overlay class="inset-0" accessible={false} focusable={false} onPress={closeMenu} />;

/** A button with a menu, which hangs from it or stands `beside` it. The button may show that it is open. */
export function MenuButton(props: {
  items: () => Items;
  beside?: "start" | "end";
  children: (open: () => boolean) => JSX.Element;
  class?: string;
}) {
  const me = {};
  const open = following(() => current() === me);
  return (
    <>
      <If when={open()}>
        <Veil />
      </If>
      <Menu
        class={props.class}
        open={open()}
        onOpenChange={(e) => (e.open ? current.set(me) : closeMenu())}
        placement={props.beside ? "right" : "bottom"}
        align={props.beside}
        offset={6}
        {...look()}
        trigger={props.children(open)}
      >
        <Lines of={props.items()} />
      </Menu>
    </>
  );
}

/** What is on top in the main window: that itself, or a picture out of its letter. */
type Layer = "window" | "picture";
/** What is asked for with the other button of the mouse, and where. */
type Asked = { items: Items; at: Point & { side?: "left" }; over: Layer };

/** Opens a menu at a point of the main window, unless there is nothing for it. */
export const menuAt = (at: Asked["at"], items: Items, over: Layer = "window") =>
  items.some((group) => group.length) && current.set({ items, at, over } satisfies Asked);

/** What opens a menu there: the other button of the mouse, or a finger that rests on it. */
export function asking(items: () => Items, over?: Layer) {
  const ask = ({ pagePosition }: { pagePosition: Point }) => menuAt(pagePosition, items(), over);
  const rest = (e: PressEvent) => {
    void Haptics.impact();
    ask(e);
  };
  return { onContextMenu: ask, onLongPress: touch ? rest : undefined };
}

/** Where a menu was asked for last, for what is to come up there next. */
export let spot: ViewRef | undefined;

/** Where the menus under the pointer open. */
export function PointerMenu(props: { over?: Layer }) {
  let here: ViewRef | undefined;
  const asked = () => {
    const menu = current() as Partial<Asked> | null;
    return menu?.over === (props.over ?? "window") ? (menu as Asked) : null;
  };
  const open = following(() => asked() !== null);
  effect(() => void (open() && (spot = here)));
  // It stays what it was and where it was while it closes.
  const last = computed<Asked | null>((before) => asked() ?? before ?? null);
  return (
    <>
      <If when={open()}>
        <Veil />
      </If>
      <Menu
        class="absolute top-0 left-0"
        open={open()}
        onOpenChange={(e) => !e.open && closeMenu()}
        placement={last()?.at.side ?? "bottom"}
        offset={2}
        {...look()}
        trigger={
          <View
            ref={(view) => (here = view)}
            class="pointer-events-none absolute"
            style={{ left: last()?.at.x ?? 0, top: last()?.at.y ?? 0 }}
          />
        }
      >
        <Each of={last() ? [last()!] : []}>{(asked) => <Lines of={asked().items} />}</Each>
      </Menu>
    </>
  );
}

/** What would stand alone between two lines goes with what is alone before it. */
function gathered(groups: Items): Items {
  const all: Items = [];
  let alone = false;
  for (const group of groups) {
    if (alone && group.length === 1) all.at(-1)!.push(...group);
    else all.push([...group]);
    alone = group.length === 1;
  }
  return all;
}

/** The items as they were when the menu opened, so that what one of them changes is not seen while it closes. */
function Lines(props: { of: Items }) {
  const all = untracked(() => props.of);
  const short = touch ? all.flat().filter(({ tile }) => tile) : [];
  // One alone is a line like the rest.
  const tiles = short.length > 1 ? short : [];
  const some = all.map((group) => group.filter((item) => !tiles.includes(item))).filter((group) => group.length);
  const groups = touch ? gathered(some) : some;
  // The keys at their ends do the same here as elsewhere, to what the menu is about.
  const bound = all.flat().flatMap(({ shortcut, onSelect }) => {
    const run = () => {
      closeMenu();
      onSelect?.();
    };
    return shortcut ? [[shortcut, run] as const] : [];
  });
  effect(() => {
    if (menuOpen()) return keymap.bind(Object.fromEntries(bound), { when: "always", overFocused: true, scope: "app" });
  });
  return (
    <View class={untracked(small) ? "p-2.5" : ""}>
      <If when={tiles.length}>
        <View class={`min-w-[304px] flex-row gap-2 ${groups.length ? "pb-2" : ""}`}>
          <Each of={tiles}>{(item) => <Tile {...item()} />}</Each>
        </View>
      </If>
      <Groups of={groups} />
    </View>
  );
}

const Groups = (props: { of: Items }) => (
  <Each of={props.of}>
    {(group, at) => (
      <>
        <If when={at()}>
          <MenuSeparator class="mx-2.5 my-1.5 h-px bg-border" />
        </If>
        <Each of={group()}>{(item) => <Line {...item()} />}</Each>
      </>
    )}
  </Each>
);

const Tile = (props: Item) => (
  <MenuItem
    role={props.checked === undefined ? undefined : "menuitemradio"}
    checked={props.checked}
    accessibilityLabel={props.label}
    onSelect={props.onSelect}
    class="min-w-0 flex-1 items-center gap-1.5 rounded-[18px] bg-hover px-1 pt-3 pb-2.5 focus:bg-selected active:bg-press"
  >
    <Icon
      name={props.icon!}
      class={`size-[21px] ${props.checked ? "tint-primary" : props.destructive ? "tint-destructive" : "tint-foreground"}`}
    />
    <Text
      maxFontSizeMultiplier={1.2}
      adjustsFontSizeToFit
      class={`line-clamp-1 max-w-full text-center text-xs font-medium ${props.checked ? "text-primary" : "text-foreground"}`}
    >
      {props.tile}
    </Text>
  </MenuItem>
);

const line = `flex-row items-center focus:bg-selected active:bg-press ${touch ? "min-h-[46px] gap-3.5 rounded-[18px] px-3.5 py-2" : "min-h-[34px] gap-3 rounded-[10px] px-2.5 py-1"}`;

function Line(props: Item) {
  const { label, aside, checked, onSelect, leads } = props;
  const Way = (props: Item) => (
    <View accessibilityLabel={aloud(label, aside)} class={line}>
      <Words {...props} />
    </View>
  );
  if (leads)
    return (
      <Submenu trigger={<Way {...props} />} back={<Way label={label} icon="chevron-left" />}>
        <Groups of={untracked(leads).filter((group) => group.length)} />
      </Submenu>
    );
  return (
    <MenuItem
      role={checked === undefined ? undefined : "menuitemradio"}
      checked={checked}
      accessibilityLabel={aloud(label, aside)}
      onSelect={onSelect}
      class={line}
    >
      <Words {...props} />
    </MenuItem>
  );
}

/** What stands in a line. */
function Words(props: Item) {
  const { label, icon, dot, picture, aside, shortcut, checked, destructive, leads } = props;
  return (
    <>
      <View class={`items-center ${touch ? "w-5" : "w-4"}`}>
        <If when={icon}>
          <Icon name={icon!} class={`${touch ? "size-5" : ""} ${destructive ? "tint-destructive" : ""}`} />
        </If>
        <If when={dot}>
          <View class={`size-2 rounded-full ${dot}`} />
        </If>
        <If when={picture}>
          <Image src={`data:image/png;base64,${picture}`} class="-m-0.5 size-5" />
        </If>
      </View>
      <Text class={`min-w-0 shrink grow truncate ${rowText} ${destructive ? "text-destructive" : "text-foreground"}`}>
        {label}
      </Text>
      <If when={aside}>
        <Text class={`min-w-0 shrink-[1000] truncate ${rowText} text-muted-foreground`}>{aside}</Text>
      </If>
      <If when={!touch && shortcut}>
        <Text class="pl-4 text-xs text-faint">{keys(shortcut!)}</Text>
      </If>
      <If
        when={leads}
        else={checked !== undefined && <Icon name="check" class={`tint-primary ${checked ? "" : "opacity-0"}`} />}
      >
        <Icon name="chevron-right" class="tint-faint" />
      </If>
    </>
  );
}
