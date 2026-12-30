// On a phone there is one thing at a time. The list is always there, and the letter that is open lies over it.
import { batch, effect, signal, untracked } from "nsh";
import { createNavStack } from "nsh/base";
import { inside, leaving, picks, query, recalled, select, selected } from "../src/mail";

export type Route = "list" | "letter";
export const nav = createNavStack<Route>(["list"]);

/** Whether the letter lies over the list. */
export const covered = () => nav.routes().includes("letter");
/** Whether the user is taking it off with a finger, or with Android's button. It stays what it is until it is gone. */
const parting = signal(false);
export const reading = () => covered() && !parting();

/**
 * Has the letter come when one is opened, and go once there is none, and none that is still on its way to somewhere. What
 * a letter leads to that is looked for in all mail is found in the list.
 */
export function follow() {
  effect(() => {
    recalled();
    untracked(() => query() !== null && !inside() && reading() && back());
  });
  effect(() => {
    const open = selected() !== null && !picks().length;
    const goes = leaving().length > 0;
    untracked(() => {
      if (open && !covered()) nav.push("letter");
      else if (!open && covered() && !goes) nav.remove("letter");
    });
  });
}

/** Heard by the list, to go back to its top. */
export const topped = signal(0);

/** Goes back to the list. The page leaves with the letter on it, so that is put down only after it. */
export function back() {
  nav.pop();
  queueMicrotask(() => select(null));
}

/** What the page of the letter tells of its way. */
export const way = {
  // One that the app has taken off is no longer there when it begins to go.
  onTransitionStart: ({ closing }: { closing: boolean }) => parting.set(closing && covered()),
  onGestureCancel: () => parting.set(false),
  onDismiss: () =>
    batch(() => {
      select(null);
      parting.set(false);
    }),
};
