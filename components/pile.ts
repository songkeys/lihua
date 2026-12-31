// The open letter with the blue sheet under it that it is answered on, and how the two share the room beside the list.
// Each is as high as what it says, as long as there is as much room.
import {
  type AnimatedValue,
  batch,
  computed,
  effect,
  fontScale,
  type MouseEvent,
  signal,
  untracked,
  type ViewRef,
} from "nsh";
import { desk } from "../src/desk";
import { advised, answerable, asked, beside, foremost, onDesk, sheetOf, written } from "../src/letters";
import {
  after,
  conversation,
  drafts,
  inList,
  type Leaving,
  leaving,
  MAIN,
  onTheWay,
  type Open,
  returning,
  rows,
  selected,
  type Spot,
  strange,
  unfolded,
} from "../src/mail";
import type { Draft, Thread } from "../src/native";
import { letterKeeps, setLetterKeeps } from "../src/prefs";
import { laidOut } from "../src/reader";
import { touch } from "../ui/touch";
import { follow, QUICK } from "./motion";

/** What lies there. What leaves is the very thing that lay there, so each has a `key` of its own. */
export type Lying = {
  key: string;
  /** The sheet of paper it is on, if that is one that other letters were on before. */
  paper?: string;
  /** What is told to leave, or to come back: a conversation or a draft. */
  id: string;
  open?: Open;
  /** The blue sheet under this letter, if it has one, and whether this is that and not the letter. */
  sheet?: string;
  blue?: boolean;
  /** Whether the blue sheet is unfolded: something is written there, or it was taken out to be read. */
  out: boolean;
  /** Whether it is written on. */
  writes?: boolean;
  draft?: Draft;
  leaves?: Leaving;
  /** Whether it only lies ready out of sight, to be there at once when it is opened. */
  ahead?: boolean;
  /** When a letter was opened, if it was since it lies there. */
  since?: number;
  /** How many letters it lay behind until then. One from before the last in the list is as far on the other side. */
  behind?: number;
  /** Whether it was opened instead of another one, which stays in the list. */
  turned?: boolean;
};

/** Whether there is something written to it already, and that was taken out there to be read. */
const reads = (at: Spot, { id }: Thread) => at.pulled() && at.open()?.thread.id === id && written(id).length > 0;

/**
 * Whether there is a blue sheet: under every letter that can be answered, and where an answer is written already. With
 * somebody new it is asked first whether they may write at all.
 */
const answers = (open: Open, out: boolean) =>
  out || strange(open.thread) || answerable(open) || asked(open) !== null || foremost(open.thread.id) !== undefined;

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
        const others = ahead().filter(({ thread }) => thread.id !== id);
        try {
          const open = unfolded(id);
          ready.set(laidOut(open.main) ? [...others, open] : others);
        } catch {
          // It is gone, and the list has not heard of that yet.
        }
      }, still);
      return () => clearTimeout(timer);
    });
  soon(after, 300);
  soon(near, 80);
}

/** A letter by itself, which has the room there beside the sheet it is answered on. */
export function letterOf(at: Spot, open: Open): Lying {
  const { id } = open.thread;
  const writes = beside(id, at) !== null;
  const out = writes || reads(at, open.thread);
  return { key: id, id, open, sheet: answers(open, out) ? sheetOf(id) : undefined, out, writes };
}

/** A letter that is open, and the sheet it is answered on. `before` is what lay there until now. */
function opened(open: Open, before: Lying[]): Lying[] {
  const { id } = open.thread;
  const last = before.find((one) => one.open && !one.blue && !one.leaves && !one.ahead);
  const letter: Lying = { ...letterOf(MAIN, open), since: Date.now() };
  if (last?.id === id) Object.assign(letter, { since: last.since, behind: last.behind, turned: last.turned });
  else if (!returning() && !(last && letter.since! - last.since! < QUICK)) {
    const at = (id: string) => untracked(rows).findIndex((row) => row.id === id);
    letter.turned = last !== undefined && !leaving().some((one) => one.id === last.id);
    letter.behind = lay.indexOf(id) + 1 || (letter.turned ? Math.sign(at(id) - at(last!.id)) : 0);
  }
  // Under a letter that has none it lies there without any height, to slide out as soon as one is asked for. One that
  // takes the place of another comes to a letter that lies there already.
  const key = sheetOf(id);
  const behind = last?.id === id ? before.find((one) => one.key === key)?.behind : letter.behind;
  return [letter, { ...letter, key, blue: true, behind }];
}

/** How many sheets are kept for pages: for the open one, the next, the one that is pointed at, and the one before. */
const PAPERS = 4;
let made = 0;

/**
 * Lays what is shown as a page on a sheet that is there already, whose web view is awake and shows it at once: a new one
 * takes half a second, for which only what is got ready has the time. A letter that is done with lies on its own, out of
 * sight, until another one needs that. So whoever goes back to it finds it as it was.
 */
function onPapers(all: Lying[], before: Lying[]): Lying[] {
  const isPage = ({ open, blue }: Lying) => open !== undefined && !blue && laidOut(open.main);
  // The one that was read last is taken last.
  const free = before.filter((one) => one.paper && isPage(one) && !all.some(({ key }) => key === one.key));
  let many = before.filter(({ paper }) => paper).length;
  const laid = all.map((one) => {
    const there = before.find(({ key }) => key === one.key);
    if (there || !isPage(one)) return { ...one, paper: there?.paper };
    const old = one.ahead && many < PAPERS ? undefined : free.shift()?.paper;
    if (!old) many++;
    return { ...one, paper: old ?? `paper ${++made}` };
  });
  const kept = free.slice(Math.max(0, many - PAPERS));
  return [...kept.map((one) => ({ ...one, leaves: undefined, ahead: true })), ...laid];
}

export const lying = computed<Lying[]>((before = []) => {
  /** What leaves goes as it lay. An answer has a way of its own, and a letter takes the sheet along that lies there. */
  const was = (key: string | undefined, leaves?: Leaving) =>
    before
      .filter((one) => one.key === key)
      .map((one) => ({ ...one, ...(torn(one) && !one.blue ? whole : {}), id: leaves?.id ?? one.id, leaves }));
  /** Whether the sheet under a letter goes out by itself, so that the letter is seen as it was without it. */
  const torn = ({ sheet }: Lying) => leaving().some((one) => sheet && one.sheet === sheet);
  const whole = { sheet: undefined, out: false, writes: false };
  const over = returning()?.over?.thread.id;
  // What is written on is not there to be read as well.
  const draft = conversation()
    ? undefined
    : drafts().find(({ id }) => id === selected() && id !== onDesk()?.kept()?.id);
  const since = (id: string) => before.find(({ key }) => key === id)?.since;
  const all = [
    ...ahead().map((open) => ({ ...letterOf(MAIN, open), since: since(open.thread.id), ahead: true })),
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
  const once = all.filter(({ key }, at) => !all.slice(at + 1).some((one) => one.key === key));
  return onPapers(once, before);
});

/** The letter that is open now, or the one that goes out and is read by itself. */
const front = () => lying().findLast((one) => !one.leaves && !one.blue && !one.ahead);

/** Of how many that is remembered: whoever goes back to one sees it as high as it was at once. */
const KNOWN = 20;
/** Tells how high something there would be with all it says in view. */
export function want({ wants }: Spot, key: string, height: number) {
  if (Math.abs((wants()[key] ?? 0) - height) < 1) return;
  const others = Object.entries(wants()).filter(([one]) => one !== key);
  wants.set({ ...Object.fromEntries(others.slice(-KNOWN)), [key]: height });
}

/** Before it is known, a letter on the desk is as high as the one that lay there last. */
let latest = Infinity;

/** The least height of the blue sheet once it is unfolded, and how much is always seen of the letter over it. */
const LEAST = 220;
const HEAD = 120;
/** The share of the room that a long letter keeps while it is answered, until the user moves the edge between the two. */
const KEEPS = 0.44;
/** What they give it while they move that. */
const moving = signal<number | null>(null);
const keeps = () => moving() ?? (Number(letterKeeps()) || KEEPS);

/** Has the edge follow the pointer, to where that is in the room there. */
export function moveEdge(at: Spot, to: number) {
  const room = at.desk().room.height;
  moving.set(Math.max(HEAD, Math.min(to, room - LEAST)) / room);
}
/** Leaves it where it is now, for every other answer too. */
export const leaveEdge = () =>
  batch(() => {
    if (moving() !== null) setLetterKeeps(String(moving()));
    moving.set(null);
  });
/** Puts it back where it was at first. */
export const resetEdge = () => setLetterKeeps("");

/** Whether what an assistant advises about an invitation stands over the buttons, as there is no room for it beside them. */
export function overButtons(at: Spot, open: Open) {
  const meeting = asked(open)?.main.meeting;
  if (!meeting || at.desk().letter.width >= 600 * fontScale()) return false;
  // Those for a finger are larger, and leave no room beside them.
  return touch || (meeting.answer === null && advised(open) !== undefined);
}

/**
 * How high the edge of the blue sheet is that looks out from under a letter: a line, two about what an agent wrote there
 * or what was sent off, or a question.
 */
export function edge(at: Spot, open: Open) {
  const draft = foremost(open.thread.id);
  /** The larger words of a tablet go on in a second line there. */
  const narrow = touch && at.desk().letter.width < 600 * fontScale();
  const lines = () => {
    if (strange(open.thread)) return narrow ? 146 : 122;
    if (overButtons(at, open)) return narrow && advised(open) ? 138 : 112;
    return draft && draft.state !== "editing" ? 70 : 54;
  };
  return Math.round(lines() * Math.max(1, fontScale()));
}

/**
 * How a letter and the blue sheet under it share the room. A sheet that is written on takes all that the letter leaves,
 * so that nothing moves as the words on it grow more. In a window of their own the two always fill it.
 */
export function share(at: Spot, { open, sheet, out, writes }: Lying) {
  const room = at.desk().room.height;
  const main = at === MAIN;
  const words = Math.min(at.wants()[open!.thread.id] ?? (main ? latest : room), room);
  if (!sheet) return { white: main ? words : room, blue: 0 };
  const most = room - Math.min(words, keeps() * room);
  const needs = writes ? most : Math.min(at.wants()[sheet] ?? most, most);
  const blue = Math.round(out ? Math.max(LEAST, needs) : edge(at, open!));
  return { white: Math.round(main ? Math.min(words, room - blue) : room - blue), blue };
}

/** The same for a blue sheet that lies there by itself. */
export const alone = (key: string) => Math.min(Math.max(LEAST, MAIN.wants()[key] ?? Infinity), desk().room.height);

/** How high it all lies there now. */
export const tall = computed(() => {
  const one = front();
  if (!one) return 0;
  const { white, blue } = one.open ? share(MAIN, one) : { white: 0, blue: alone(one.key) };
  if (!one.open || MAIN.wants()[one.key]) latest = white + blue;
  return white + blue;
});

/** The middle of what lies there, about which it turns and flies. */
export const centre = () => ({
  x: desk().letter.left + desk().letter.width / 2,
  y: desk().top + (tall() || desk().room.height) / 2,
});

/**
 * Lets a sheet glide to its new place and height there. With the window it changes at once, and also with the pointer
 * that moves its edge; and so it does with the letter `on` it, or without one that is seen.
 */
export function sliding({ desk }: Spot, place: () => unknown, on: () => string | undefined = () => "") {
  let sheet: ViewRef | undefined;
  let [last, room, letter] = untracked(() => [String(place()), desk(), on()]);
  effect(() => {
    const [now, at, one] = [String(place()), desk(), on()];
    if (now !== last && at === room && one !== undefined && one === letter && moving() === null) follow(sheet);
    [last, room, letter] = [now, at, one];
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
