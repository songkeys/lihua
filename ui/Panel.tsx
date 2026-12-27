import {
  type Bounds,
  computed,
  fontScale,
  type JSX,
  LayoutAnimation,
  linkedSignal,
  reduceMotion,
  type Signal,
  Text,
  View,
  type ViewRef,
  windowSize,
} from "nsh";
import { Popover } from "nsh/base";
import { t } from "nsh/i18n";
import { IconButton } from "./Button";

/** What a question hangs from, or stands beside. Without that it is in the middle of the window. */
export type Asked = { by?: ViewRef; side: "top" | "right" | "bottom" };

/** Asks something next to what it is about. */
export function Panel<T extends Asked>(props: {
  asked: Signal<T | null>;
  width: number;
  onClose?: () => void;
  children: (ask: T, close: () => void) => JSX.Element;
}) {
  const close = () => props.asked.set(null);
  // What was asked stays the same while the panel closes.
  const ask = computed((before?: T | null): T | null => props.asked() ?? before ?? null);
  /** Whether it hangs over or under what it is for, and not beside that. */
  const hangs = () => ask()?.side !== "right";

  const by = computed(() => ask()?.by);
  /** How it lines up with that, also once something else is asked there. */
  const align = linkedSignal<"start" | "center" | "end">(() => (by(), "start"));
  /** Where it reaches past the window, it moves over. */
  const keepIn = ({ origin, size }: Bounds) => {
    // It has a place before it has a height.
    if (!size.height) return;
    const { width, height } = windowSize();
    const out = hangs() ? origin.x + size.width > width : origin.y + size.height > height;
    if (out) align.set(align() === "start" ? "center" : "end");
  };
  /** As wide as its words need, however large they are. */
  const width = () => props.width * Math.max(1, fontScale());
  return (
    <Popover
      class="absolute top-[24%] left-1/2"
      style={{ marginLeft: -width() / 2 }}
      open={props.asked() !== null}
      onOpenChange={(e) => !e.open && close()}
      onClose={() => props.onClose?.()}
      onPosition={({ bounds }) => keepIn(bounds)}
      anchor={by()}
      placement={ask()?.side}
      align={align()}
      offset={10}
      margin={14}
      popupClass="rounded-[18px] bg-popover-solid shadow-2xl ring-1 ring-input transition-[opacity,transform] duration-180 ease-out"
      popupStyle={{ width: width() }}
      popupStartingClass="opacity-0 scale-[0.98]"
      popupEndingClass="opacity-0 duration-120"
      trigger={<View />}
    >
      {/* Room to grow: while its size changes, the panel is cut off where what is in it ended before. */}
      <View class="pointer-events-none absolute inset-x-0 -inset-y-80" />
      <View class="overflow-hidden rounded-[18px]">
        <Each of={ask() ? [ask()!] : []}>{(ask) => props.children(ask(), close)}</Each>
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
    // For those who want less to move, the panel has its new size at once.
    update: reduceMotion() ? undefined : { type: "easeOut" },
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

/** The field of a panel where something is typed or looked for among its rows. */
export const panelField = (margins: string) => ({
  searchBarClass: `${margins} flex-row items-center rounded-[12px] border border-input pr-1 pl-2`,
  searchClass: "h-9 flex-1 text-sm text-foreground placeholder:text-muted-foreground",
});
