import {
  type Bounds,
  cleanup,
  computed,
  fontScale,
  type JSX,
  LayoutAnimation,
  linkedSignal,
  signal,
  Text,
  untracked,
  View,
  type ViewRef,
} from "nsh";
import { Popover, Sheet } from "nsh/base";
import { t } from "nsh/i18n";
import { small } from "../src/desk";
import { sizeHere, windowHere } from "../src/windows";
import { card } from "./below";
import { IconButton } from "./Button";
import { menuOpen } from "./Menu";
import { touch } from "./touch";

/** Round as the menus are, where what is in it is round and large, for fingers. */
const round = touch ? "rounded-[24px]" : "rounded-[18px]";

/** What a question hangs from, or stands beside. Without that it is in the middle of its window. */
export type Asked = { window: string; by?: ViewRef; side: "top" | "right" | "bottom" | "left" };

const panels: { (): Asked | null; set(ask: null): void }[] = [];
/** The panel that asks something in a window, which has the keys then. */
export const askedIn = (window: string) => panels.find((panel) => panel()?.window === window);

/** What a panel hung from that was closed by a press beside it, for as long as that press may last. */
let closed: ViewRef | undefined;

/** What a panel asks. The press that closes it may be on the button that it hangs from, which does not ask again then. */
export function panelFor<T extends Asked>() {
  const asked = signal<T | null>(null);
  const set = (ask: T | null) => {
    if (!ask?.by || ask.by !== closed) asked.set(ask);
  };
  const panel = Object.assign(() => asked(), { set });
  panels.push(panel);
  return panel;
}

/** Asks something next to what it is about, if that is in this window. There is one question at a time in all of them. */
export function Panel<T extends Asked>(props: {
  asked: ReturnType<typeof panelFor<T>>;
  width: number;
  onClose?: () => void;
  children: (ask: T, close: () => void) => JSX.Element;
}) {
  const [here, room] = [windowHere(), sizeHere()];
  const asked = () => (props.asked()?.window === here ? props.asked() : null);
  const close = () => props.asked.set(null);
  cleanup(() => here !== "main" && untracked(asked) && close());
  // What was asked stays the same while the panel closes.
  const ask = computed((before?: T | null): T | null => asked() ?? before ?? null);
  /** Whether it hangs over or under what it is for, and not beside that. */
  const hangs = () => ask()?.side === "top" || ask()?.side === "bottom";

  const by = computed(() => ask()?.by);
  /** How it lines up with that, also once something else is asked there. */
  const align = linkedSignal<"start" | "center" | "end">(() => (by(), "start"));
  /** Where it reaches past the window, it moves over. */
  const keepIn = ({ origin, size }: Bounds) => {
    // It has a place before it has a height.
    if (!size.height) return;
    const { width, height } = room();
    const out = hangs() ? origin.x + size.width > width : origin.y + size.height > height;
    if (out) align.set(align() === "start" ? "center" : "end");
  };
  /** As wide as its words need, however large they are. */
  const width = () => props.width * Math.max(1, fontScale());
  const Asks = () => <Each of={ask() ? [ask()!] : []}>{(ask) => props.children(ask(), close)}</Each>;
  if (untracked(small))
    return (
      <Sheet
        open={asked() !== null}
        onOpenChange={(e) => !e.open && close()}
        onClose={() => props.onClose?.()}
        closeOnSwipe
        {...card()}
      >
        <Asks />
      </Sheet>
    );
  return (
    <Popover
      class="absolute top-[24%] left-1/2"
      style={{ marginLeft: -width() / 2 }}
      open={asked() !== null}
      onOpenChange={(e) => {
        if (e.open) return;
        if (e.reason === "pressOutside") {
          closed = by();
          setTimeout(() => (closed = undefined), 400);
        }
        close();
      }}
      // What is chosen from a menu over it is none of its business.
      closeOnPressOutside={!menuOpen()}
      onClose={() => props.onClose?.()}
      onPosition={({ bounds }) => keepIn(bounds)}
      anchor={by()}
      placement={ask()?.side}
      align={align()}
      offset={10}
      margin={14}
      popupClass={`${round} bg-popover-solid shadow-2xl ring-1 ring-input transition-[opacity,transform] duration-180 ease-out`}
      popupStyle={{ width: width() }}
      popupStartingClass="opacity-0 scale-[0.98]"
      popupEndingClass="opacity-0 duration-120"
      trigger={<View />}
    >
      {/* Room to grow: while its size changes, the panel is cut off where what is in it ended before. */}
      <View class="pointer-events-none absolute inset-x-0 -inset-y-80" />
      <View class={`overflow-hidden ${round}`}>
        <Asks />
      </View>
    </Popover>
  );
}

/** In the update that follows, something else takes the place of what is in the panel, which glides to its new size. */
export function changeOver() {
  const fade = { type: "easeOut", property: "opacity" } as const;
  LayoutAnimation.configureNext({
    duration: 220,
    create: fade,
    update: { type: "easeOut" },
    delete: { ...fade, duration: 90 },
  });
}

/** What is asked, at the top of a panel, and the way out of it. */
export const Title = (props: { children: string; note?: string; onClose: () => void }) => (
  <View class="flex-row items-start pt-4 pr-3 pb-2 pl-5">
    <View class="min-w-0 flex-1">
      <Text class="text-base font-semibold text-foreground">{props.children}</Text>
      <If when={props.note}>
        <Text class="mt-0.5 text-sm text-pretty text-muted-foreground">{props.note}</Text>
      </If>
    </View>
    <IconButton small icon="x" label={t("close")} shortcut="escape" onPress={props.onClose} class="-mt-0.5" />
  </View>
);

/** The rows of a panel to choose from, and the one of them that Return takes. Fingers press on theirs. */
export const panelRow = `active:bg-press ${touch ? "rounded-[18px] px-3.5" : "rounded-[10px] px-3"}`;
export const lit = touch ? "" : "focus:bg-selected";

/** The field of a panel where something is typed or looked for among its rows. */
export const panelField = (margins: string) => ({
  searchBarClass: `${margins} flex-row items-center border border-input ${touch ? "rounded-[18px] pr-1.5 pl-3" : "rounded-[12px] pr-1 pl-2"}`,
  searchClass: `flex-1 text-foreground caret-primary placeholder:text-muted-foreground ${touch ? "min-h-11 text-base" : "min-h-9 text-sm"}`,
});
