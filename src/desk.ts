// Where things lie in the window: the rail with the pages at the left, the list beside it, and then the open letter. On a
// tablet the list and the letter each have a dock under them that is in reach of a thumb, and no rail. On a phone there
// is one of the two at a time.
import { computed, keyboardFrame, platform, reservedRegions, safeArea, windowSize } from "nsh";
import { Window } from "nsh/desktop";
import { touch } from "../ui/touch";

/** What the bar over the letter takes, and what stands over the list. The window's buttons lie at the same height. */
export const TOP = 54;
/** How wide the rail is: the window's buttons on a Mac lie in the middle of it. */
export const RAIL = 72;
/** What stays free around the letter. */
export const MARGIN = 12;
/** What is clear of the window's buttons, which are at the right everywhere but on a Mac. */
const CLEAR = platform.os === "macos" ? 24 : 56;

const between = (least: number, value: number, most: number) => Math.round(Math.max(least, Math.min(value, most)));

/** Whether there is little height, as on a phone that lies on its side. */
export const low = () => touch && windowSize().height < 480;

/**
 * Whether there is only room for one thing at a time: the list, or the letter that is open. A computer always has room for
 * both. What counts as its window can be a small one that has only a letter in it. A phone that lies on its side is wide
 * enough for both, but then there is too little of either.
 */
export const small = computed(() => touch && (windowSize().width < 700 || low()));

/**
 * How high the dock is, and what stays free under it: the line that phones have there, or Android's three buttons. An
 * iPhone keeps more free for its line than it takes.
 */
export const DOCK = 54;
export const under = () => {
  const { bottom } = safeArea();
  return platform.os === "android" ? Math.max(bottom + 4, 16) : Math.max(bottom - 10, 12);
};

/** A sheet of paper there, which goes nearly from edge to edge. */
export const EDGE = 8;

/**
 * Whether the app is in a window that an iPad has put its buttons on, in the corner at the top left. The system has all of
 * that side kept free for them, but there is nothing under them.
 */
export const windowed = () => platform.idiom === "pad" && safeArea().left > 0;
/** How far they push aside what stands in that corner. */
export const PUSH = 52;
/** The same on a sheet that covers all of the window, as they do where there is only room for one thing at a time. */
export const pushed = () => (windowed() && small() ? PUSH : 0);
/** Where something begins that reaches into that corner: under those buttons, or else right under the clock. */
export const clear = () => safeArea().top + (windowed() ? 40 : 6);

/**
 * A phone that folds keeps a column free at one side, shut and also open, for its clock and its camera and for what one
 * presses. A dock stands on end there, in line with them, and all there is to read has the full height beside it.
 */
export const column = computed(() => {
  const { left, right } = safeArea();
  if (platform.idiom !== "phone" || Math.abs(left - right) < DOCK + EDGE) return null;
  const side: "left" | "right" = left > right ? "left" : "right";
  // The clock and the camera are at the top of it, or at the foot when the phone is turned around.
  const { height } = windowSize();
  let [top, foot] = [safeArea().top + EDGE, under()];
  for (const { kind, bounds } of reservedRegions()) {
    if (kind !== "occlusion") continue;
    const { origin, size } = bounds;
    if (origin.y + size.height / 2 < height / 2) top = Math.max(top, origin.y + size.height);
    else foot = Math.max(foot, height - origin.y);
  }
  return { side, width: Math.max(left, right), foot, height: height - top - foot };
});

/** Where such a phone is folded that is half open and held like a book: the list ends there, and the letters begin. */
const crease = () =>
  reservedRegions().find(({ kind, bounds: { size } }) => kind === "division" && size.height > size.width)?.bounds;

/** The same on a phone. What lies there goes on behind the clock at the top and under the dock, and rests between them. */
function inHand(width: number, height: number) {
  const { left, right } = safeArea();
  const top = clear();
  const foot = column() ? under() : under() + DOCK + 14;
  // On its side, what there is to read stays clear of its round corners and of the camera.
  const [before, after] = windowed() ? [0, 0] : [left, right].map((side) => Math.max(0, side - EDGE));
  const list = { left: before, width: width - before - after };
  const room = { left: list.left + EDGE, width: list.width - 2 * EDGE, height: height - top - foot };
  const middle = list.left + list.width / 2;
  // Over the cat there is no room for words where the screen is low. They stand beside it.
  const cat = low() ? Math.min(340, height * 0.74) : Math.min(list.width, 420);
  return {
    width,
    height,
    top,
    foot,
    list: { ...list, top: safeArea().top + 6, foot },
    room,
    letter: { ...room, margin: Math.max(between(18, list.width * 0.052, 28), Math.round((room.width - 680) / 2)) },
    step: 0,
    middle,
    nap: low() ? list.left + 0.73 * list.width : middle,
    rest: Math.round(low() ? top + 80 + 0.373 * cat : top + room.height / 2 + 28),
    fold: cat / 2,
    said: low() ? { left: room.left, width: room.width / 2 } : room,
    above: low() ? -60 - cat / 4 : 44,
    cat,
  };
}

/** A letter, and how far from its edges its words begin: a line is never too long to be read with ease. */
const letter = (left: number, width: number) => ({
  left,
  width,
  margin: between(Math.min(36, width * 0.085), (width - 660) / 2, 100),
});
/** How wide one is at most. */
const WIDEST = 860;

/** What there is around the letters where there is room for both: over them, under them, the list, and what follows at the right. */
function beside(width: number) {
  if (!touch) {
    const list = { left: RAIL, width: between(284, width * 0.3, 392), top: TOP, foot: MARGIN };
    return { top: TOP, foot: MARGIN, list, left: list.left + list.width + 6, end: MARGIN };
  }
  const [top, dock] = [safeArea().top + 6, under() + DOCK + 14];
  const folded = crease();
  const wide = folded ? Math.round(folded.origin.x) : between(330, width * 0.34, 390);
  const list = { left: 0, width: wide, top, foot: dock };
  return {
    top,
    foot: column() ? under() : dock,
    list,
    left: folded ? Math.round(folded.origin.x + folded.size.width) : wide + 6,
    end: column()?.width ?? MARGIN,
  };
}

/** What stays free at both sides of what goes over all of a phone, for all that is on it to be clear of them. */
export const sides = () => {
  const { width, list } = desk();
  return { paddingLeft: list.left, paddingRight: width - list.left - list.width };
};

export const desk = computed(() => {
  const { width, height } = windowSize();
  if (small()) return inHand(width, height);
  const { top, foot: usual, list, left, end } = beside(width);
  // The keys of a tablet take the lower part of the desk.
  const foot = touch ? Math.max(usual, keyboardFrame().height + EDGE) : usual;
  const room = { left, width: width - left - end, height: height - top - foot };
  /** How far each of the letters under the open one looks out at its side. */
  const step = between(24, (room.width - 740) / 2, 58);
  const wide = Math.min(WIDEST, room.width - 2 * step);
  const middle = left + room.width / 2;
  /** The middle of what is said where no letter lies, and how much room the cat has there. */
  const rest = Math.round((top + height - usual + MARGIN) / 2 + 34);
  const fold = between(304, (height - top - usual + MARGIN) * 0.485, 372);
  return {
    width,
    height,
    /** Where letters begin, and what stays free under them. */
    top,
    foot,
    /** The list, and what stays free over and under that. */
    list,
    /** All the room beside the list. */
    room,
    /** The open letter. */
    letter: letter(left + Math.round((room.width - wide) / 2) - step, wide),
    step,
    middle,
    /** Where the cat lies, from the left and from the top. */
    nap: middle,
    rest,
    fold,
    /** Where the words about an empty page are, and the room between them and the cat under them. */
    said: room,
    above: between(28, height * 0.16 - 68, 64),
    /** How large the cat is: the tip of its tail stays clear of the edge of the window. */
    cat: Math.min(fold * 1.4, (height - 24 - rest) / 0.587),
  };
});

/** What a letter has to know of the desk it lies on. */
export type Measures = Pick<ReturnType<typeof desk>, "top" | "room" | "letter" | "step">;

/** How large the window of a letter is until the user makes it another size. */
export const WINDOW = { width: 760, height: 800 };
/** The desk in a window that a letter has to itself. */
export const deskIn = (window: string) =>
  computed((): Measures => {
    const { width, height } = Window.get(window)?.state()?.contentBounds.size ?? WINDOW;
    const room = { left: MARGIN, width: width - 2 * MARGIN, height: height - TOP - MARGIN };
    const wide = Math.min(WIDEST, room.width);
    return { top: TOP, room, letter: letter(room.left + Math.round((room.width - wide) / 2), wide), step: 0 };
  });

/** Where the letter lies that greets, by itself and with the blue sheet beside it that it is answered on. */
export const doorstep = computed(() => {
  const { width: all, height } = windowSize();
  const width = all - (column()?.width ?? 0);
  const room = width - 48;
  const letter = Math.min(600, Math.round(room * 0.53));
  const blue = Math.min(500, room - letter);
  // On a tablet it stays over the keys.
  const [over, below] = touch ? [safeArea().top + 6, keyboardFrame().height + 24] : [CLEAR, 24];
  const tall = Math.min(height - over - below, 800);
  return {
    width,
    height,
    letter,
    blue,
    /** How far from the edges of the letter its words begin. */
    margin: letter < 560 ? 40 : 56,
    /** Whether its words have to be smaller for all of it to be in view, and how far they may grow with the text size. */
    low: height < 740 || small(),
    most: small() ? undefined : Math.max(1.1, Math.min(height / 660, 1.3)),
    /** How high the blue sheet is, and where it begins. */
    tall,
    top: Math.round((over + height - below - tall) / 2),
    alone: Math.round((width - letter) / 2),
    pair: Math.round((width - letter - blue) / 2),
  };
});
