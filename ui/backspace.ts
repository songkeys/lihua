import { cleanup, effect, keymap } from "nsh";
import { touch } from "./touch";

/** A key that is held comes again sooner than this, and a finger later. */
const HELD = 120;

/**
 * For a field that follows what was chosen already: with nothing `typed`, Backspace takes the last of that `back`, one
 * for each press. A key that is held to delete what was typed stops there. What this returns is the field's
 * `onKeyPress`.
 */
export function backspace(focused: () => boolean, typed: () => string | null, back: () => void) {
  if (!touch) {
    effect(() => {
      if (focused() && !typed()) cleanup(keymap.bind("backspace", back, { when: "always", forFocus: true }));
    });
    return;
  }
  // The keys on glass fire no bindings on an iPhone. On Android this one does, but again and again while it is held.
  let last = 0;
  return ({ key }: { key: string }) => {
    if (key !== "Backspace") return;
    const held = Date.now() - last < HELD;
    last = Date.now();
    if (!typed() && !held) back();
  };
}
