/**
 * For words that may be cut short at the end of a line. The system takes a Chinese comma before the dots for half as wide
 * as it is, which puts them past the end, so there is room for them.
 */
export const roomForDots = "-mr-2.5 pr-2.5";
export const oneLine = `truncate ${roomForDots}`;
