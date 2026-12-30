// On a phone there is one thing at a time. The list is always there, and the letter that is open lies over it.
import { batch, effect, signal, untracked } from "nsh";
import { createNavStack } from "nsh/base";
import { inside, leaving, picks, query, recalled, select, selected } from "../src/mail";

export type Route = "list" | "letter";
export const nav = createNavStack<Route>(["list"]);

/** Whether the letter is on its way out, as also a finger can take it. Until it is gone it stays what it is. */
const parting = signal(false);
export const reading = () => nav.routes().includes("letter") && !parting();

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
    const parts = parting();
    untracked(() => {
      const there = nav.routes().includes("letter");
      if (open && !there && !parts) nav.push("letter");
      else if (!open && there && !goes) nav.remove("letter");
    });
  });
}

/** Heard by the list, to go back to its top. */
export const topped = signal(0);

/** Goes back to the list. */
export function back() {
  parting.set(true);
  nav.pop();
}

/** What the page of the letter tells of its way. */
export const way = {
  onTransitionStart: ({ closing }: { closing: boolean }) => parting.set(closing),
  onGestureCancel: () => parting.set(false),
  onTransitionEnd: ({ closing }: { closing: boolean }) => closing && gone(),
  onDismiss: () => gone(),
};

function gone() {
  if (!untracked(parting)) return;
  batch(() => {
    select(null);
    parting.set(false);
  });
}
