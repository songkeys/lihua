// The open letter with the blue sheet under it that it is answered on, and how the two share the room beside the list.
// Each is as high as what it says, as long as there is as much room.
import { type AnimatedValue, computed, effect, fontScale, type MouseEvent, signal, untracked, type ViewRef } from "nsh";
import { desk, TOP } from "../src/desk";
import { answerable, beside, foremost, onDesk, sheetOf, written } from "../src/letters";
import {
  after,
  conversation,
  drafts,
  inList,
  type Leaving,
  leaving,
  onTheWay,
  type Open,
  pulled,
  returning,
  rows,
  selected,
  strange,
  unfolded,
} from "../src/mail";
import type { Draft, Thread } from "../src/native";
import { laidOut } from "../src/reader";
import { follow, QUICK } from "./motion";

/** What lies there. What leaves is the very thing that lay there, so each has a `key` of its own. */
export type Lying = {
  key: string;
  /** What is told to leave, or to come back: a conversation or a draft. */
  id: string;
  open?: Open;
  /** The blue sheet under this letter, if it has one, and whether this is that and not the letter. */
  sheet?: string;
  blue?: boolean;
  /** Whether the blue sheet is unfolded: something is written there, or it was taken out to be read. */
  out: boolean;
  draft?: Draft;
  leaves?: Leaving;
  /** Whether it only lies ready out of sight, to be there at once when it is opened. */
  ahead?: boolean;
  /** When a letter was opened. */
  since?: number;
  /** How many letters it lay behind until then. One from before the last in the list is as far on the other side. */
  behind?: number;
  /** Whether it was opened instead of another one, which stays in the list. */
  turned?: boolean;
};

const answering = (thread: Thread) =>
  beside(thread.id) !== null || (pulled() && selected() === thread.id && written(thread.id).length > 0);

/**
 * Whether there is a blue sheet: under every letter that can be answered, and where an answer is written already. With
 * somebody new it is asked first whether they may write at all.
 */
const answers = (open: Open, out: boolean) =>
  out || strange(open.thread) || answerable(open) || foremost(open.thread.id) !== undefined;

/** The letters that lay under the open one until now. */
let lay: string[] = [];
export const lies = (ids: string[]) => void (lay = ids);

/** The thread in the list that the pointer was moved to. */
export const pointed = signal<string | null>(null);
let pointer = "";
/** Tells that the pointer is over a thread. A list that moves under one that rests says nothing. */
export function point(id: string, { pagePosition: { x, y } }: MouseEvent) {
  const at = `${x} ${y}`;
  if (at !== pointer) pointed.set(id);
  pointer = at;
}

const near = computed(() => (pointed() !== selected() && inList(pointed()) ? pointed() : null));
const ready = signal<Open[]>([]);
/** The letters that lie ready to be opened: the one after the open one, and the one that is pointed at. */
export const ahead = computed(() =>
  ready().filter(({ thread: { id } }) => id !== selected() && (id === after() || id === near())),
);

/**
 * Gets them ready once nothing moves. Only pages need that: it takes most of a second for one to be seen, and words are
 * there at once.
 */
export function foresee() {
  const soon = (which: () => string | null, still: number) =>
    effect(() => {
      const id = which();
      if (!id || onTheWay()) return;
      const timer = setTimeout(() => {
        const open = unfolded(id);
        const others = ahead().filter(({ thread }) => thread.id !== id);
        ready.set(laidOut(open.main) ? [...others, open] : others);
      }, still);
      return () => clearTimeout(timer);
    });
  soon(after, 300);
  soon(near, 80);
}

/** A letter by itself, which has the room beside the sheet it is answered on. */
function letterOf(open: Open): Lying {
  const { id } = open.thread;
  const out = answering(open.thread);
  return { key: id, id, open, sheet: answers(open, out) ? sheetOf(id) : undefined, out };
}

/** A letter that is open, and the sheet it is answered on. `before` is what lay there until now. */
function opened(open: Open, before: Lying[]): Lying[] {
  const { id } = open.thread;
  const last = before.find((one) => one.open && !one.blue && !one.leaves && !one.ahead);
  const letter: Lying = { ...letterOf(open), since: Date.now() };
  if (last?.id === id) Object.assign(letter, { since: last.since, behind: last.behind, turned: last.turned });
  else if (!returning() && !(last && letter.since! - last.since! < QUICK)) {
    const at = (id: string) => untracked(rows).findIndex((row) => row.id === id);
    letter.turned = last !== undefined && !leaving().some((one) => one.id === last.id);
    letter.behind = lay.indexOf(id) + 1 || (letter.turned ? Math.sign(at(id) - at(last!.id)) : 0);
  }
  return letter.sheet ? [letter, { ...letter, key: letter.sheet, blue: true }] : [letter];
}

export const lying = computed<Lying[]>((before = []) => {
  /** What leaves goes as it lay. An answer has a way of its own, and a letter takes the sheet along that lies there. */
  const was = (key: string | undefined, leaves?: Leaving) =>
    before
      .filter((one) => one.key === key)
      .map((one) => ({ ...one, ...(torn(one) && !one.blue ? whole : {}), id: leaves?.id ?? one.id, leaves }));
  /** Whether the sheet under a letter goes out by itself, so that the letter is seen as it was without it. */
  const torn = ({ sheet }: Lying) => leaving().some((one) => sheet && one.sheet === sheet);
  const whole = { sheet: undefined, out: false };
  const over = returning()?.over?.thread.id;
  // What is written on is not there to be read as well.
  const draft = conversation()
    ? undefined
    : drafts().find(({ id }) => id === selected() && id !== onDesk()?.kept()?.id);
  const all = [
    ...ahead().map((open) => ({ ...letterOf(open), ahead: true })),
    // It gives way to the one that comes back.
    ...(over ? [...was(over), ...was(sheetOf(over))] : []),
    ...(conversation()
      ? opened(conversation()!, before)
      : draft
        ? [{ key: draft.id, id: draft.id, out: true, draft }]
        : []),
    ...leaving().flatMap((one) => (one.open ? [...was(one.id, one), ...was(sheetOf(one.id), one)] : [])),
    ...leaving().flatMap((one) =>
      one.draft && !one.letter && !one.sheet
        ? [{ key: one.id, id: one.id, out: true, draft: one.draft, leaves: one }]
        : [],
    ),
    ...leaving().flatMap((one) => (one.sheet ? was(one.sheet, one) : [])),
  ];
  // What is there twice is what leaves.
  return all.filter(({ key }, at) => !all.slice(at + 1).some((one) => one.key === key));
});

/** The letter that is open now, or the one that goes out and is read by itself. */
const front = () => lying().findLast((one) => !one.leaves && !one.blue && !one.ahead);

/** How high each of them would be with all it says in view: letters by their conversation, others by their own name. */
const wants = signal<Record<string, number>>({});
export function want(key: string, height: number) {
  if (Math.abs((wants()[key] ?? 0) - height) < 1) return;
  const there = Object.entries(wants()).filter(([one]) => lying().some(({ key }) => key === one));
  wants.set({ ...Object.fromEntries(there), [key]: height });
}

/** Before it is known, a letter is as high as the one that lay there last. */
let latest = Infinity;

/** The least height of the blue sheet once it is unfolded. */
const LEAST = 220;
/** The share of the room that a long letter keeps while it is answered. */
const KEEPS = 0.42;

/**
 * How high the edge of the blue sheet is that looks out from under a letter: a line, two about what an agent wrote there
 * or what was sent off, or a question.
 */
export function edge({ thread }: Open) {
  const draft = foremost(thread.id);
  const lines = strange(thread) ? 122 : draft && draft.state !== "editing" ? 70 : 54;
  return Math.round(lines * Math.max(1, fontScale()));
}

/** How a letter and the blue sheet under it share the room. */
export function share({ open, sheet, out }: Lying) {
  const room = desk().room.height;
  const words = wants()[open!.thread.id] ?? Math.min(latest, room);
  if (!sheet) return { white: Math.min(words, room), blue: 0 };
  const most = room - Math.min(words, KEEPS * room);
  const blue = Math.round(out ? Math.max(LEAST, Math.min(wants()[sheet] ?? most, most)) : edge(open!));
  return { white: Math.round(Math.min(words, room - blue)), blue };
}

/** The same for a blue sheet that lies there by itself. */
export const alone = (key: string) => Math.min(Math.max(LEAST, wants()[key] ?? Infinity), desk().room.height);

/** How high it all lies there now. */
export const tall = computed(() => {
  const one = front();
  if (!one) return 0;
  const { white, blue } = one.open ? share(one) : { white: 0, blue: alone(one.key) };
  if (!one.open || wants()[one.key]) latest = white + blue;
  return white + blue;
});

/** The middle of what lies there, about which it turns and flies. */
export const centre = () => ({
  x: desk().letter.left + desk().letter.width / 2,
  y: TOP + (tall() || desk().room.height) / 2,
});

/** Lets a sheet glide to its new place and height. With the window it changes at once, and so it does while it is `hidden`. */
export function sliding(place: () => unknown, hidden = () => false) {
  let sheet: ViewRef | undefined;
  let [last, room] = untracked(() => [String(place()), desk()]);
  effect(() => {
    const [now, at] = [String(place()), desk()];
    if (now !== last && at === room && !untracked(hidden)) follow(sheet);
    [last, room] = [now, at];
  });
  return (view: ViewRef) => (sheet = view);
}

/**
 * How a sheet lies that is `place` letters under the open one: it looks out at the side, a little turned. A high one is
 * turned less, for its corner not to reach the edge of the window.
 */
export function lean(place: AnimatedValue) {
  const by = (most: number) => place.interpolate({ inputRange: [-2, 2], outputRange: [-most, most] });
  return [{ translateX: by(2 * desk().step) }, { rotateZ: by(Math.min(2.1, 690 / tall())) }];
}
