import { createAnimatedValue, type JSX, signal, View } from "nsh";
import { Haptics } from "nsh/mobile";
import { Icon } from "./Icon";
import type { IconName } from "./icons";

const tones = {
  done: { bare: "bg-done-soft", armed: "bg-done", icon: "tint-done" },
  primary: { bare: "bg-primary-soft", armed: "bg-primary", icon: "tint-primary" },
  destructive: { bare: "bg-destructive-soft", armed: "bg-destructive", icon: "tint-destructive" },
  plain: { bare: "bg-selected", armed: "bg-muted-foreground", icon: "tint-muted-foreground" },
};

/** What happens to a row that is pushed to one side. */
export type Side = {
  icon: IconName;
  tone: keyof typeof tones;
  run: () => void;
  /** It asks for something first, so the row comes back. */
  asks?: boolean;
};
export type Sides = { right: Side; left?: Side };

/** From here on a row goes when it is let go, and from there on at once. */
const ARMED = 72;
const FAR = 200;
/** A touchpad does not say when the fingers leave it. They have if nothing comes for this many milliseconds, … */
const STILL = 140;
/** … or if this many steps in a row got shorter, as they do when a push runs out by itself. */
const ROLLING = 6;

/** The one row that is being pushed: which way, whether it would go, and whether it is on its way out. */
type Push = { id: string; to: "left" | "right"; armed: boolean; gone?: boolean };
const pushed = signal<Push | null>(null, {
  equals: (a, b) => a?.id === b?.id && a?.to === b?.to && a?.armed === b?.armed && a?.gone === b?.gone,
});
const offset = createAnimatedValue(0);

let at = 0;
let step = 0;
let shorter = 0;
/** Whether this push has had its effect. What is left of it has none. */
let spent = false;
let still: ReturnType<typeof setTimeout> | undefined;

function push(id: string, by: number, sides: Sides) {
  clearTimeout(still);
  still = setTimeout(() => {
    if (!spent) letGo(id, sides);
    at = step = shorter = 0;
    spent = false;
  }, STILL);
  if (spent) return;
  shorter = Math.abs(by) < step ? shorter + 1 : 0;
  step = Math.abs(by);
  at = sides.left ? at + by : Math.max(0, at + by);
  offset.set(at);
  const far = Math.abs(at);
  const armed = far >= ARMED;
  if (armed && !pushed()?.armed) Haptics.selection();
  pushed.set({ id, to: at < 0 ? "left" : "right", armed });
  if (far >= FAR || (armed && shorter >= ROLLING)) letGo(id, sides);
}

async function letGo(id: string, sides: Sides) {
  spent = true;
  const to = at < 0 ? "left" : "right";
  const side = Math.abs(at) < ARMED ? null : sides[to]!;
  const rest = () => pushed()?.id === id && pushed.set(null);
  if (side && !side.asks) {
    pushed.set({ id, to, armed: true, gone: true });
    await offset.timing(at < 0 ? -420 : 420, { duration: 160, easing: "easeOut" });
    side.run();
    // It stays away until the other rows have closed the gap.
    setTimeout(rest, 240);
  } else {
    side?.run();
    if ((await offset.spring(0, { stiffness: 420, damping: 38 })).finished) rest();
  }
}

/** A row that two fingers on a touchpad push aside. */
export function Swipe(props: { id: string; sides: Sides; children?: JSX.Element }) {
  const mine = () => (pushed()?.id === props.id ? pushed() : null);
  return (
    <View
      onWheel={(e) => e.deltaMode === "points" && push(props.id, -e.delta.x, props.sides)}
      panActivation={{ activeOffsetX: 10, failOffsetY: 10 }}
    >
      <If when={mine()}>
        {(push) => {
          const side = () => props.sides[push().to] ?? props.sides.right;
          const tone = () => tones[side().tone];
          return (
            <View
              class={`absolute inset-0 justify-center rounded-[10px] px-[27px] ${push().to === "left" ? "items-end" : "items-start"} ${push().armed ? tone().armed : tone().bare} ${push().gone ? "opacity-0 transition-opacity delay-80 duration-100" : "transition-colors duration-120"}`}
            >
              <View class={`transition-transform duration-120 ${push().armed ? "scale-110" : "scale-90"}`}>
                <Icon name={side().icon} class={`size-[18px] ${push().armed ? "tint-background" : tone().icon}`} />
              </View>
            </View>
          );
        }}
      </If>
      <View
        class={mine() ? "pointer-events-none rounded-[10px] bg-list" : ""}
        style={{ translate: mine() ? [offset, 0] : undefined }}
      >
        {props.children}
      </View>
    </View>
  );
}
