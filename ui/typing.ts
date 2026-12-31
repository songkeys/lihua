import { Keyboard, platform } from "nsh";
import { touch } from "./touch";

/** Whether more is to come from the field that is written in. */
let open = false;
/** What waits for that. */
let next: (() => void) | null = null;

function go() {
  const run = next;
  next = null;
  run?.();
}

function tell(now: boolean) {
  open = now;
  if (!open) go();
}

/**
 * What a field takes that a button sends the words of. One that an input method is still at is only shown there, and
 * one that a phone is about to correct is not corrected yet: both are done as the field is left. On a computer the
 * mouse leaves it by itself, VoiceOver on a Mac does not.
 */
export const typing: {
  onFocus?: () => void;
  onBlur?: () => void;
  onCompositionChange?: (e: { composing: boolean }) => void;
} = touch
  ? { onFocus: () => tell(true), onBlur: () => tell(false) }
  : { onCompositionChange: ({ composing }) => tell(composing) };

/** Does something with what was typed as soon as all of it is there. */
export function onceTyped(run: () => void) {
  if (!open) return run();
  next = run;
  // On Linux some input methods leave to the app which keys send, and drop what they are at as the field is left. They
  // have to be done first, as elsewhere, where every key is theirs until then.
  if (platform.os === "linux") return void setTimeout(() => (next = null), 100);
  Keyboard.dismiss();
  // Nobody is to wait for a field that does not say that it was left.
  setTimeout(go, 500);
}
