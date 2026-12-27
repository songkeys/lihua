import {
  colorScheme,
  createAnimatedValue,
  effect,
  Image,
  type KeyframeValue,
  lifecycle,
  reduceMotion,
  ShaderEffect,
} from "nsh";
import day from "../assets/cat.webp";
import night from "../assets/cat-night.webp";
import { tinted } from "../src/colors";
import { tint } from "../src/prefs";
import { ALIVE } from "./alive";

/** The middle of its body in the picture. */
const BODY = { x: 0.478, y: 0.373 };

/**
 * The tabby the app is named after, asleep on the desk with `at` in the middle of it. The letters lie on it, so that
 * mostly its tail is all one sees. Once one sees the `whole` of it, it can be seen to breathe.
 */
export function Cat(props: { at: { x: number; y: number }; size: number; seen: boolean; whole: boolean }) {
  const breath = createAnimatedValue(0);
  const sway = createAnimatedValue(0);
  const flick = createAnimatedValue(0);
  const whole = createAnimatedValue(0);
  let seen = false;
  effect(() => {
    // It goes as it was seen last.
    if (!props.seen) return void (seen = false);
    const all = props.whole ? 1 : 0;
    // It is all there before the last letter lifts, and until the first has come to lie on it.
    if (seen) void whole.timing(all, { duration: 120, delay: all ? 0 : 240 });
    else whole.set(all);
    seen = true;
  });
  const alive = () => props.seen && lifecycle() === "active" && !reduceMotion();
  effect(() => {
    if (alive() && props.whole)
      void breath.keyframes(BREATH, { duration: 3900, iterations: "infinite", frameRate: 30 });
    else void breath.timing(0, { duration: 700 });
  });
  // Now and then it dreams, and the tail twitches.
  effect(() => {
    if (!alive()) return;
    let next: ReturnType<typeof setTimeout>;
    const dream = () => {
      const hard = 0.6 + Math.random() * 0.4;
      void flick.spring(0, { velocity: -2.4 * hard, stiffness: 70, damping: 5 });
      void sway.spring(0, { velocity: -0.42 * hard, stiffness: 18, damping: 4 });
      next = setTimeout(dream, 6000 + Math.random() * 13_000);
    };
    next = setTimeout(dream, 2600);
    return () => clearTimeout(next);
  });
  return (
    <ShaderEffect
      source={ALIVE}
      uniforms={{ ink: tinted("#54749a", tint()), breath, sway, flick, whole }}
      // It is gone before the letters over it are.
      class={`pointer-events-none absolute transition-opacity ${props.seen ? "duration-240" : "opacity-0 duration-90"}`}
      style={{
        width: props.size,
        height: props.size,
        left: props.at.x - props.size * BODY.x,
        top: props.at.y - props.size * BODY.y,
      }}
      accessibilityElementsHidden
    >
      <Image src={colorScheme() === "dark" ? night : day} class="size-full" />
    </ShaderEffect>
  );
}

/** In faster than out, and a rest after it. */
const BREATH: KeyframeValue[] = [
  { offset: 0, value: 0, easing: "easeInOut" },
  { offset: 0.38, value: 1, easing: "easeInOut" },
  { offset: 0.88, value: 0, easing: "linear" },
  { offset: 1, value: 0 },
];
