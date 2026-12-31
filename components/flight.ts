import {
  cleanup,
  computed,
  createAnimatedValue,
  effect,
  reduceMotion,
  signal,
  untracked,
  type ViewStyle,
  windowSize,
} from "nsh";
import { FLIGHT, goesAt, LYING, landed, leaving, returned, returning, type Where } from "../src/mail";
import { placeOf } from "./Rail";

type Point = { x: number; y: number };

/** The moments before it goes, in milliseconds: the mark is down, and the paper has given way to it. */
const DOWN = 90;
const GIVEN = 165;
/** On the way back it is laid down in this time. */
const HOME = 420;

/** Thrown: slow to leave the hand, and still fast as it arrives. */
const thrown = (t: number) => (t <= LYING ? 0 : ((t - LYING) / (FLIGHT - LYING)) ** 2.2);

/** A curve as the points it goes through, close enough together for no corner to be seen. */
const STEPS = 28;
export const through = (last: number, at: (t: number) => number) => {
  const inputRange = Array.from({ length: STEPS + 1 }, (_, i) => (i / STEPS) * last);
  return { inputRange, outputRange: inputRange.map(at) };
};

/**
 * Lets what is dealt with go: it is held for its mark if it gets one, gives a little under it, and is thrown on to where
 * it is found again. Once it has its stamp it goes out over the upper edge of the window, and what is thrown away over
 * the lower one. Taken back, it comes the same way.
 * `middle` tells where on the window it lies, and what it turns and shrinks about.
 */
export function flight(id: () => string, middle: () => Point | Promise<Point>) {
  const going = computed(() => leaving().find((one) => one.id === id()));
  const coming = computed(() => (returning()?.ids.includes(id()) ? returning()! : undefined));
  /** The time since it was dealt with. Back, it runs from the end of that to its beginning. */
  const clock = createAnimatedValue(untracked(coming) ? FLIGHT : 0);
  let away = false;
  const from = signal<Point>({ x: 0, y: 0 });
  const goal = signal<Point & { small: number }>({ x: 0, y: 0, small: 1 });
  const aim = async (to: Where) => {
    const [tab, here] = await Promise.all([placeOf(to)?.measure(), middle()]);
    from.set(here);
    if (!tab) {
      const { height } = windowSize();
      return goal.set({ x: 60, y: (to === "gone" ? 1.42 : -0.42) * height - here.y, small: 0.6 });
    }
    const { x, y } = tab.pagePosition;
    const { width, height } = tab.bounds.size;
    goal.set({ x: x + width / 2 - here.x, y: y + height / 2 - here.y, small: 0.05 });
  };
  effect(() => {
    const gone = going();
    const back = coming();
    if (gone) {
      clock.set(goesAt(gone));
      void untracked(() => aim(gone.to))
        .then(() => clock.timing(FLIGHT, { duration: FLIGHT - goesAt(gone), easing: "linear" }))
        .then(() => going() === gone && landed(gone));
    } else if (back) {
      // What is still on its way there turns round where it is.
      if (!away) clock.set(FLIGHT);
      void untracked(() => aim(back.from))
        .then(() => clock.timing(LYING, { duration: HOME, easing: [0.3, 0.5, 0.2, 1] }))
        .then(() => coming() === back && returned());
    } else clock.set(0);
    away = Boolean(gone || back);
  });
  // Put away before it was there.
  cleanup(() => {
    const one = untracked(going);
    if (one) landed(one);
    else if (untracked(coming)) returned();
  });
  const by = (at: (t: number) => number) => clock.interpolate(through(FLIGHT, at));
  /** What the paper gives, as the mark comes down on it. */
  const given = (t: number) =>
    t < DOWN || t > LYING ? 0 : t < GIVEN ? (t - DOWN) / (GIVEN - DOWN) : 1 - (t - GIVEN) / (LYING - GIVEN);
  const flying = () => Boolean(going() || coming());
  const style = (): ViewStyle | undefined => {
    if (!flying()) return undefined;
    // For those who want less to move it lies there with its mark for a moment, and is gone.
    if (reduceMotion())
      return { opacity: by((t) => (t < 0.45 * FLIGHT ? 1 : Math.max(0, 1 - (t / FLIGHT - 0.45) / 0.3))) };
    const { x, y, small } = goal();
    return {
      // It arrives as the letter it is.
      opacity: by((t) => (small < 0.1 && t > FLIGHT * 0.985 ? 0 : 1)),
      transform: [
        { translateX: by((t) => x * thrown(t)) },
        { translateY: by((t) => y * thrown(t) + 2 * given(t)) },
        { scale: by((t) => 1 - (1 - small) * thrown(t) - 0.012 * given(t)) },
        { rotateZ: by((t) => (small < 0.1 ? -8 : 5) * thrown(t)) },
      ],
    };
  };
  return { flying, back: () => coming() !== undefined, from, style };
}
