import {
  type AnimatedValue,
  computed,
  createAnimatedValue,
  effect,
  type JSX,
  linkedSignal,
  type Point,
  platform,
  Scroll,
  type ScrollRef,
  Text,
  View,
} from "nsh";
import { Haptics } from "nsh/mobile";
import { Icon } from "./Icon";
import type { IconName } from "./icons";
import { touch } from "./touch";

/** What becomes of a row that is pushed aside. */
export type Act = {
  icon: IconName;
  /** In a word, or two. */
  name: string;
  tone: "done" | "pin" | "primary" | "destructive";
  run: () => void;
  /** The row goes. Any other comes back. */
  leaves?: boolean;
  /** It asks something first, next to the row, which is back in its place by then. */
  asks?: boolean;
};
/**
 * What a push to a side does: a little way, and further on, where nothing is done by accident. A row does not move to a
 * side that has neither.
 */
type Side = { near?: Act; far?: Act };
export type Sides = { right: Side; left: Side };
/**
 * Whether there is a further on. Windows does not say when the fingers leave the touchpad, and lets what they pushed glide
 * on. So nothing tells a flick from a long push there, and it would throw letters away.
 */
export const goesFar = platform.os !== "windows";

/** From here on it does the near one, and from there on the far one. */
const NEAR = 64;
const FAR = 180;
/**
 * So long it shows past NEAR before it can do the far one, in milliseconds. A flick is over sooner. Where it came over
 * from the other side, it has to show there as long for the near one too: whoever only takes it back often goes too far.
 */
const SEEN = 200;
/** No list is as wide, so a row that is pushed this far is out of it. On a phone the list is all there is. */
const OUT = touch ? 620 : 420;

/** What is uncovered beside a row. */
type Push = {
  to: keyof Sides;
  /** Whether letting go does nothing yet, the near one or the far one. */
  stage: 0 | 1 | 2;
  /** The one that is shown. */
  act: Act;
  /** The color of the first one that way, and that of the one after it. */
  tones: [Act["tone"], Act["tone"]?];
  /** The row is on its way out. */
  goes?: boolean;
};

const room = ({ near, far }: Side) => (near || far ? OUT : 0);

/**
 * A row that is pushed aside, by two fingers on a touchpad or by one on a screen. It is a view that scrolls sideways, so
 * that it follows them as anything that scrolls does. As it snaps to its place, NSH moves either it or the list, whichever
 * way they go first.
 */
export function Swipe(props: { id: string; sides: Sides; children?: JSX.Element }) {
  let scroll!: ScrollRef;
  // Rows are used again for other letters.
  const id = computed(() => props.id);
  /**
   * What is uncovered beside it, from when it leaves its place until it is back. Acts are made anew whenever they are
   * read, so they are not compared: the one that is shown first stays, and is the one that is done.
   */
  const push = linkedSignal<Push | null>(() => (id(), null), {
    equals: (a, b) => a?.to === b?.to && a?.stage === b?.stage && a?.goes === b?.goes,
  });
  /** Where it shows as NSH counts, which is below 0 to the right. */
  const place = createAnimatedValue(0);
  /** How far to the right it is, and how far it was when they took it, on its way home. */
  let at = 0;
  let from = 0;
  let held = false;
  /** The side they pushed it to first, past NEAR. */
  let side: keyof Sides | undefined;
  /** For how long it has shown past NEAR. Below 0 that does not count yet. */
  let seen = 0;
  /** What letting go does, as they felt it last. */
  let felt: Push["stage"] = 0;
  /** What is asked once it is back. */
  let ask: (() => void) | undefined;
  let next: ReturnType<typeof setTimeout> | undefined;

  const sides = (): Sides => {
    const { right, left } = props.sides;
    return goesFar ? props.sides : { right: { near: right.near }, left: { near: left.near } };
  };
  const go = (to: number, animated = true) => scroll.scrollTo({ x: -to, animated });
  /** Shows what letting go would do now, and lets them feel when that changes. */
  const show = () => {
    const to = at < 0 ? "left" : "right";
    const went = Math.min(Math.abs(at), to === "left" ? from - at : at - from);
    // On the other side it is a new push.
    if (went < NEAR || push()?.to !== to) seen = side && side !== to ? -SEEN : 0;
    if (went >= NEAR) side ??= to;
    const { near, far } = sides()[to];
    const stage = far && went >= FAR && seen >= SEEN ? 2 : near && went >= NEAR && seen >= 0 ? 1 : 0;
    if (stage !== felt) Haptics.selection();
    felt = stage;
    const first = near ?? far;
    const act = [first, near, far][stage];
    push.set(at && first && act ? { to, stage, act, tones: [first.tone, near && far?.tone] } : null);
  };
  let frame = 0;
  /** Looks after it in every frame, from when they move it until they let go. */
  const watch = (last: number) => {
    show();
    frame = requestAnimationFrame((now) => {
      // While the computer is too busy to draw it nobody sees it.
      seen += Math.min(now - last, 34);
      watch(now);
    });
  };
  const leave = () => {
    held = false;
    cancelAnimationFrame(frame);
    frame = 0;
  };

  const take = () => {
    held = true;
    from = at;
    side = ask = undefined;
    seen = felt = 0;
  };
  const moved = (e: { offset: Point }) => {
    at = Math.round(-e.offset.x);
    if (held && !frame) watch(performance.now());
    // Keys would move it too.
    if (at && !held && !push()) go(0, false);
  };
  /** Does what is shown, and nothing else. */
  const letGo = () => {
    if (!held) return;
    // A flick may be over before anything is shown. The far one is only done where it was.
    if (push()?.stage !== 2) seen = Math.min(seen, 0);
    show();
    leave();
    const last = push();
    const act = last?.stage ? last.act : null;
    if (last && act?.leaves) {
      push.set({ ...last, goes: true });
      go(last.to === "right" ? OUT : -OUT);
      // The list closes over it as it goes. Where it stays in the list after all, it comes back.
      setTimeout(act.run, 130);
      next = setTimeout(() => go(0), 420);
    } else {
      if (act?.asks) ask = act.run;
      else act?.run();
      go(0);
    }
  };
  const rest = () => {
    if (at) return;
    push.set(null);
    ask?.();
    ask = undefined;
  };
  /** The room for a push to the right. */
  const lead = computed(() => room(sides().right));
  // NSH counts from where that begins, which would leave the row out there. So it is put in its place, and again when it
  // is used for another letter, or gets that room later.
  effect(() => {
    id();
    lead();
    go(0, false);
    return () => {
      leave();
      clearTimeout(next);
      ask = undefined;
    };
  });
  return (
    <Scroll
      ref={scroll}
      horizontal
      // On its way out it is not caught any more.
      scrollable={!push()?.goes}
      snapToOffsets={[0]}
      bounces={false}
      // A mouse has no fingers that let go, so its wheel does not move it.
      wheelLineHeight={0.01}
      scrollbar={false}
      accessible={false}
      // A row that was looked for is opened by one press, with the keyboard still there.
      keyboardShouldPersistTaps="handled"
      contentInset={{ left: lead(), right: room(sides().left) }}
      scrollValue={place}
      onScroll={moved}
      onScrollDragStart={take}
      onScrollDragEnd={letGo}
      onScrollEnd={rest}
      class="rounded-[12px]"
      contentClass="w-full"
    >
      <If when={push()}>{(push) => <Uncovered push={push()} place={place} />}</If>
      <View class={`w-full ${push() ? "pointer-events-none" : ""}`}>{props.children}</View>
    </Scroll>
  );
}

/** What comes out from under a row beside it: what will be done to it, pale until it would be. */
function Uncovered(props: { push: Push; place: AnimatedValue }) {
  const act = () => props.push.act;
  const tone = () => act().tone;
  const stage = computed(() => props.push.stage);
  const on = () => stage() > 0;
  const size = createAnimatedValue(1);
  effect(() => {
    if (!stage()) return;
    size.set(0.72);
    void size.spring(1, { stiffness: 620, damping: 20 });
  });
  const opacity = props.place.interpolate({
    inputRange: [-54, -34, 34, 54],
    outputRange: [1, 0, 0, 1],
    extrapolate: "clamp",
  });
  // The word goes with the row until it is a little past FAR, and stays there when the row goes on.
  const translate = props.place.interpolate({
    inputRange: [-OUT, -230, 230, OUT],
    outputRange: [230 - OUT, 0, 0, OUT - 230],
  });
  // On the way to the far one its color comes gradually, but never all of it before letting go would do that. A row that
  // goes for the near one has none of it.
  const far = createAnimatedValue(0);
  const ahead = createAnimatedValue(0);
  effect(() => {
    const there = stage() === 2;
    void far.timing(there ? 1 : 0, { duration: 140 });
    void ahead.timing(there || props.push.goes ? 0 : 1, { duration: 140 });
  });
  const turning = props.place
    .interpolate({ inputRange: [-FAR, -NEAR, NEAR, FAR], outputRange: [0.7, 0, 0, 0.7], extrapolate: "clamp" })
    .mul(ahead)
    .add(far);
  const right = () => props.push.to === "right";
  // The ground is as wide as OUT. At the right it is only moved there, or there would be so much more to scroll to.
  return (
    <View
      class={`absolute inset-y-0 flex-row items-center rounded-[12px] ${props.push.goes ? "opacity-0 transition-opacity duration-200" : "transition-colors duration-80"} ${right() ? "right-full mr-1.5 justify-end" : "right-0"} ${on() ? `bg-${props.push.tones[0]}` : `bg-${props.push.tones[0]}-soft`}`}
      style={{ width: OUT, transform: right() ? undefined : [{ translateX: OUT + 6 }] }}
    >
      <If when={props.push.tones[1]}>
        {(tone) => <View class={`absolute inset-0 rounded-[12px] bg-${tone()}`} style={{ opacity: turning }} />}
      </If>
      <View class="min-w-[58px] items-center gap-px" style={{ scale: size, opacity, translate }}>
        <Icon
          name={act().icon}
          class={`size-[18px] transition-colors duration-80 ${on() ? "tint-background" : `tint-${tone()}`}`}
        />
        <Text
          class={`text-[11px]/[14px] font-semibold transition-colors duration-80 ${on() ? "text-background" : `text-${tone()}`}`}
        >
          {act().name}
        </Text>
      </View>
    </View>
  );
}
