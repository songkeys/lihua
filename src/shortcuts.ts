// The keys of what is done often: one with ⌘ that always works, and a letter by itself for whoever switched those on.
import { letterKeys } from "./prefs";

export const shortcuts = {
  done: ["mod+e", "e"],
  later: ["mod+l", "h"],
  trash: ["backspace"],
  undo: ["mod+z", "z"],
  pin: ["mod+shift+p", "p"],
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
  sentPage: ["mod+4", "4"],
  draftsPage: ["mod+5", "5"],
  trashPage: ["mod+6"],
  spamPage: ["mod+7"],
  activity: [null, "a"],
  settings: ["mod+,"],
} satisfies Record<string, [always: string | null, alone?: string]>;

export type Shortcut = keyof typeof shortcuts;

/** The key to name for something: the shortest that works. */
export function keyOf(what: Shortcut): string | undefined {
  const [always, alone]: [string | null, string?] = shortcuts[what];
  return (letterKeys() && alone) || (always ?? undefined);
}
