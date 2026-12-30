import { keyboardFrame, safeArea } from "nsh";
import { desk, EDGE } from "../src/desk";

/**
 * How what comes up from below looks where there is only room for one thing at a time: a card, laid like the letters. It
 * reaches down to the home line, or lies over the keyboard, where a sheet lets that much of itself go under the keys.
 */
export const card = () => {
  const { top, bottom } = safeArea();
  const { width, height, list } = desk();
  /** Something of the page is left to see over it, however much there is on it. */
  const maxHeight = height - top - 44;
  /** On a phone that lies on its side it is no wider than on one that stands. */
  const wide = Math.min(list.width - 2 * EDGE, 480);
  const marginLeft = list.left + (list.width - wide) / 2;
  const sides = { marginLeft, marginRight: width - marginLeft - wide };
  const typing = keyboardFrame().height > 0;
  return {
    popupClass: "rounded-[30px] bg-popover-solid shadow-2xl ring-1 ring-border",
    popupStyle: typing
      ? { maxHeight, ...sides, marginBottom: bottom + EDGE }
      : { maxHeight, ...sides, marginBottom: EDGE, paddingBottom: Math.max(bottom - EDGE, EDGE) },
    backdropClass: "bg-scrim",
  } as const;
};
