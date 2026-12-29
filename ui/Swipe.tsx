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
  type WheelEvent,
} from "nsh";
import { Haptics } from "nsh/mobile";
import { Icon } from "./Icon";
import type { IconName } from "./icons";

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
/** No list is as wide, so a row that is pushed this far is out of it. */
const OUT = 420;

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
 * Says how far to the right two fingers have gone since they began to move, and nothing until it is sure that they go
 * sideways. NSH passes over what cannot scroll the way they go and asks again with their next movement, but what it has
 * found once gets all they do. A row that could always scroll would be found by the first crooked bit of a way up or
 * down, and by keys. So it only scrolls once this is sure.
 */
function sideways() {
  let [across, along, last] = [0, 0, 0];
  return ({ delta, deltaMode }: WheelEvent) => {
    // The wheel of a mouse has no fingers that let go.
    if (deltaMode === "lines") return 0;
    const now = performance.now();
    // Fingers that stop a glide need longer than this to go on.
    if (now - last > 30) across = along = 0;
    last = now;
    across -= delta.x;
    along += Math.abs(delta.y);
    return Math.abs(across) >= Math.max(6, along) ? across : 0;
  };
}

/**
 * A row that two fingers push aside. It is a view that scrolls sideways, so that it follows them as anything that scrolls
 * does, and leaves it to the list to scroll up and down.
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
  /** Whether it is open to two fingers, so that they can take it along. */
  const open = linkedSignal(() => (id(), false));
  /** Whether they have it, and whether they have moved since. */
  let held = false;
  let moving = false;
  /** How far to the right they have gone with it, and how far it shows there, which is a moment behind. */
  let way = 0;
  let shown = 0;
  /** The side it was pushed to first, past NEAR, and whether it has come over to the other one since. */
  let side: keyof Sides | undefined;
  let turned = false;
  /** Whether it has shown out there. A flick may be over before it has. */
  let out = false;
  /** For how long it has shown past NEAR. Below 0 that does not count yet. */
  let seen = 0;
  const aim = sideways();
  /** What is to happen to it in a moment. */
  let next: ReturnType<typeof setTimeout> | undefined;
  const soon = (what: () => void, after: number) => {
    clearTimeout(next);
    next = setTimeout(what, after);
  };

  /** What is asked once it is back. */
  let ask: (() => void) | undefined;

  const sides = (): Sides => {
    const { right, left } = props.sides;
    return goesFar ? props.sides : { right: { near: right.near }, left: { near: left.near } };
  };
  const both = () => !!room(sides().left) && !!room(sides().right);
  const go = (to: number, animated = true) => scroll.scrollTo({ x: -to, animated });
  /**
   * Shows what letting go would do now. How far they went says it best. But NSH moves it too when they go up or down,
   * which does not count, and nothing is done once it is home again.
   */
  const show = () => {
    const home = Math.abs(shown) <= 10;
    const to = (home ? way || shown : shown) < 0 ? "left" : "right";
    if (side && !home) {
      out = true;
      // On the other side it is a new push.
      if (to !== side && !turned) [turned, way, seen] = [true, shown, -SEEN];
    }
    const went = to === "left" ? -way : way;
    const { near, far } = sides()[to];
    const stage = out && home ? 0 : far && went >= FAR && seen >= SEEN ? 2 : near && went >= NEAR && seen >= 0 ? 1 : 0;
    if (stage !== (push()?.stage ?? 0)) Haptics.selection();
    const first = near ?? far;
    const act = [first, near, far][stage];
    push.set((way || shown) && first && act ? { to, stage, act, tones: [first.tone, near && far?.tone] } : null);
  };
  let frame = 0;
  /** Looks after it in every frame while they have it. */
  const watch = (last: number) => {
    show();
    frame = requestAnimationFrame((now) => {
      // While the computer is too busy to draw it nobody sees it.
      seen = Math.abs(shown) < NEAR ? (turned ? -SEEN : 0) : seen + Math.min(now - last, 34);
      watch(now);
    });
  };

  /** They have gone on with it. */
  const goOn = (step: number) => {
    way += step;
    // One that bounces turns back with them at its end. Any other stands there until they are back.
    if (both()) way = Math.max(-OUT, Math.min(OUT, way));
    const to = way < 0 ? "left" : "right";
    if (Math.abs(way) >= NEAR && room(sides()[to])) side ??= to;
  };
  const feel = (e: WheelEvent) => {
    const went = aim(e);
    const step = -e.delta.x;
    if (held) {
      // What they went before they had it counts too, but at most as far as the near one: the glide of the last push may
      // be in it, where they went on at once.
      const start = Math.max(-NEAR, Math.min(NEAR, went));
      goOn(!moving && went * step > 0 ? start : step);
      moving = true;
    } else if (went && !push()?.goes && Math.abs(shown) < NEAR) {
      // On its way out it is not caught any more, and on its way home only once it shows nothing in full colour.
      open.set(true);
      // Often nobody comes: this is the glide after a flick, or they have stopped just then, or have the list already.
      soon(() => open.set(false), 300);
    }
  };
  const take = () => {
    // It was closed to them in the same moment.
    if (!open()) return go(0);
    clearTimeout(next);
    cancelAnimationFrame(frame);
    held = true;
    moving = turned = out = false;
    side = ask = undefined;
    way = seen = 0;
    watch(performance.now());
  };
  const moved = (e: { offset: Point }) => {
    shown = Math.round(-e.offset.x);
    if (!shown || held || push()) return;
    // NSH does not say so when they take it along after they had rested on it while it was closed.
    if (open()) take();
    // What gets the focus is brought a little in from the edge.
    else go(0, false);
  };
  /** Does what is shown, and nothing else. */
  const letGo = (e: { offset: Point }) => {
    if (!held) return;
    moved(e);
    // A flick may be over before anything is shown. The far one is only done where it was.
    if (push()?.stage !== 2) seen = Math.min(seen, 0);
    show();
    cancelAnimationFrame(frame);
    held = false;
    open.set(false);
    const last = push();
    const act = last?.stage ? last.act : null;
    if (last && act?.leaves) {
      push.set({ ...last, goes: true });
      go(last.to === "right" ? OUT : -OUT);
      // The list closes over it as it goes. Where it stays in the list after all, it comes back.
      setTimeout(act.run, 130);
      soon(() => go(0), 420);
    } else {
      if (act?.asks) ask = act.run;
      else act?.run();
      go(0);
    }
  };
  const rest = (e: { offset: Point }) => {
    // NSH does not always say that they let go, but always that it has come to rest.
    if (held) return letGo(e);
    if (Math.round(e.offset.x)) {
      if (!push()?.goes) go(0);
      return;
    }
    push.set(null);
    ask?.();
    ask = undefined;
  };
  // NSH begins where the inset does, with the row out to the right. So it is put in its place, and again when it is used
  // for another letter.
  effect(() => {
    id();
    go(0, false);
    return () => {
      clearTimeout(next);
      cancelAnimationFrame(frame);
      held = false;
      ask = undefined;
    };
  });
  return (
    <Scroll
      ref={scroll}
      horizontal
      scrollable={open()}
      scrollbar={false}
      accessible={false}
      contentInset={{ left: room(sides().right), right: room(sides().left) }}
      // One that bounces turns back with them at once, however far they were past its end. But it also gives a little to
      // a side that has nothing, so a row with only one does not.
      bounces={both()}
      scrollValue={place}
      onWheel={feel}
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
  // The ground is a little wider than OUT, for a row that bounces. At the right it is only moved there, or there would be
  // so much more to scroll to.
  return (
    <View
      class={`absolute inset-y-0 w-[500px] flex-row items-center rounded-[12px] ${props.push.goes ? "opacity-0 transition-opacity duration-200" : "transition-colors duration-80"} ${props.push.to === "right" ? "right-full mr-1.5 justify-end" : "right-0 translate-x-[506px]"} ${on() ? `bg-${props.push.tones[0]}` : `bg-${props.push.tones[0]}-soft`}`}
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
