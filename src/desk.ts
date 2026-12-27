// Where things lie in the window: the rail with the pages at the left, the list beside it, and then the open letter.
import { computed, platform, windowSize } from "nsh";

/** What the bar over the letter takes, and what stands over the list. The window's buttons lie at the same height. */
export const TOP = 54;
/** How wide the rail is: the window's buttons on a Mac lie in the middle of it. */
export const RAIL = 72;
/** What stays free around the letter. */
const MARGIN = 12;
/** What is clear of the window's buttons, which are at the right everywhere but on a Mac. */
const CLEAR = platform.os === "macos" ? 24 : 56;

const between = (least: number, value: number, most: number) => Math.round(Math.max(least, Math.min(value, most)));

export const desk = computed(() => {
  const { width, height } = windowSize();
  const list = { left: RAIL, width: between(284, width * 0.3, 392) };
  const left = list.left + list.width + 6;
  const room = { left, width: width - left - MARGIN, height: height - TOP - MARGIN };
  /** How far each of the letters under the open one looks out at its side. */
  const step = between(24, (room.width - 740) / 2, 58);
  const letter = Math.min(860, room.width - 2 * step);
  /** The middle of what is said where no letter lies, and how much room the cat has there. */
  const rest = Math.round((TOP + height) / 2 + 34);
  const fold = between(304, (height - TOP) * 0.485, 372);
  return {
    width,
    height,
    list,
    /** All the room beside the list. */
    room,
    /** The open letter, and how far from its edges its words begin: a line is never too long to be read with ease. */
    letter: {
      left: left + Math.round((room.width - letter) / 2) - step,
      width: letter,
      margin: between(36, (letter - 660) / 2, 100),
    },
    step,
    middle: left + room.width / 2,
    rest,
    fold,
    /** The room over the cat, up to the words about an empty page. */
    above: between(28, height * 0.16 - 68, 64),
    /** How large the cat is: the tip of its tail stays clear of the edge of the window. */
    cat: Math.min(fold * 1.4, (height - 24 - rest) / 0.587),
  };
});

/** Where the letter lies that greets, by itself and with the blue sheet beside it that it is answered on. */
export const doorstep = computed(() => {
  const { width, height } = windowSize();
  const room = width - 48;
  const letter = Math.min(600, Math.round(room * 0.53));
  const blue = Math.min(500, room - letter);
  const tall = Math.min(height - CLEAR - 24, 800);
  return {
    width,
    height,
    letter,
    blue,
    /** How far from the edges of the letter its words begin. */
    margin: letter < 560 ? 40 : 56,
    /** Whether its words have to be smaller for all of it to be in view, and how far they may grow with the text size. */
    low: height < 740,
    most: Math.max(1.1, Math.min(height / 660, 1.3)),
    /** How high the blue sheet is, and where it begins. */
    tall,
    top: Math.round((CLEAR + height - 24 - tall) / 2),
    alone: Math.round((width - letter) / 2),
    pair: Math.round((width - letter - blue) / 2),
  };
});
