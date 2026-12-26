import {
  type AnimatedValue,
  createAnimatedValue,
  type LayoutAnimationAnimation,
  reduceMotion,
  type SpringConfig,
  type ViewRef,
} from "nsh";
import { Haptics } from "nsh/mobile";

// How things move on the desk. Paper is opaque: it is covered, pulled out or thrown, and only ink and glass fade. Every
// act has one clock. Whatever moves uses one of these, so that all of it feels like the same paper.

/** An envelope opens into its letter, and a blank sheet into a page. */
export const unfold = { type: "spring", stiffness: 300, damping: 34 } as const;
/** Two sheets make room for each other. */
export const slide = { type: "spring", stiffness: 260, damping: 30 } as const;
/** The letters in the hand find their places. */
export const settle = { stiffness: 340, damping: 34 };
/** The light goes on to what is taken up next. */
export const drift = { stiffness: 90, damping: 19 };

/** Whoever goes through the letters faster than this, in milliseconds, does not see how one gives way to the next. */
export const QUICK = 220;

/** Moves something there, or for those who want less to move just puts it there. */
export const bring = (value: AnimatedValue, to: number, how: Omit<SpringConfig, "toValue">) =>
  reduceMotion() ? value.set(to) : void value.spring(to, how);

/** The same for a view that is laid out anew in this turn. */
export const follow = (view: ViewRef | undefined, how: LayoutAnimationAnimation = slide) =>
  reduceMotion() ? undefined : view?.animateLayout(how);

/** Paper that is put on the desk comes from below, from as far as that is out of the window. */
export function laid(far: number) {
  const below = createAnimatedValue(far && !reduceMotion() ? 1 : 0);
  bring(below, 0, slide);
  return { transform: [{ translateY: below.interpolate({ inputRange: [0, 1], outputRange: [0, far] }) }] };
}

/**
 * Lets the words of a letter take the place of the `others` that were read before. Some of their ink is there at once:
 * blank paper between two letters would be seen as a flash.
 */
export function coming(others = false) {
  const ink = createAnimatedValue(others && !reduceMotion() ? 0.4 : 1);
  void ink.timing(1, { duration: 180, easing: "easeOut" });
  return { opacity: ink };
}

/**
 * A stamp or a mark comes down, from 0 to 1. It is there from the start, and has all its ink as it touches the paper. A
 * finger that still rests on the touchpad feels that, unless it is part of another that is `felt` already.
 */
export async function strike(value: AnimatedValue, felt = false) {
  if (reduceMotion()) value.set(1);
  else await value.timing(1, { duration: 90, easing: "easeIn" });
  if (!felt) Haptics.impact();
}
