// The keys of what is done often: one with ⌘ that always works, and a letter by itself for whoever switched those on.
import { letterKeys } from "./prefs";

export const shortcuts = {
  done: ["mod+e", "e"],
  later: ["mod+l", "h"],
  trash: ["backspace"],
  undo: ["mod+z", "z"],
  pin: ["mod+shift+p", "p"],
  folder: ["mod+shift+m", "v"],
  read: ["mod+shift+u", "u"],
  reply: ["mod+r", "r"],
  replyAll: ["mod+shift+r", "shift+r"],
  forward: ["mod+shift+f", "f"],
  welcome: [null, "y"],
  block: [null, "n"],
  compose: ["mod+n", "c"],
  fetch: ["mod+shift+n"],
  search: ["mod+f", "/"],
  palette: ["mod+k"],
  inbox: ["mod+1", "1"],
  laterPage: ["mod+2", "2"],
  donePage: ["mod+3", "3"],
  pinsPage: ["mod+4", "4"],
  sentPage: ["mod+5", "5"],
  draftsPage: ["mod+6", "6"],
  trashPage: ["mod+7"],
  spamPage: ["mod+8"],
  activity: [null, "a"],
  settings: ["mod+,"],
} satisfies Record<string, [always: string | null, alone?: string]>;

export type Shortcut = keyof typeof shortcuts;

/** The key to name for something: the shortest that works. */
export function keyOf(what: Shortcut): string | undefined {
  const [always, alone]: [string | null, string?] = shortcuts[what];
  return (letterKeys() && alone) || (always ?? undefined);
}
