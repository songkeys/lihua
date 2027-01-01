// The keys of what is done often: one with ⌘ that always works, and one by itself for whoever switched those on. The
// user can choose others.
import { computed, keymap, platform, signal } from "nsh";
import { letterKeys, ownKeys, setOwnKeys } from "./prefs";

type Keys = readonly [always: string | null, alone: string | null];

const defaults = {
  done: ["mod+e", "e"],
  later: ["mod+l", "h"],
  trash: [null, null],
  undo: [null, "z"],
  pin: ["mod+shift+p", "p"],
  folder: ["mod+shift+m", "v"],
  read: ["mod+shift+u", "u"],
  reply: ["mod+r", "r"],
  replyAll: ["mod+shift+r", "shift+r"],
  forward: ["mod+shift+f", "f"],
  welcome: [null, "y"],
  block: [null, "n"],
  compose: ["mod+n", "c"],
  window: ["mod+o", null],
  print: ["mod+p", null],
  fetch: ["mod+shift+n", null],
  search: ["mod+f", "/"],
  palette: ["mod+k", null],
  inbox: ["mod+1", "1"],
  laterPage: ["mod+2", "2"],
  donePage: ["mod+3", "3"],
  pinsPage: ["mod+4", "4"],
  sentPage: ["mod+5", "5"],
  draftsPage: ["mod+6", "6"],
  trashPage: ["mod+7", null],
  spamPage: ["mod+8", null],
  activity: [null, "a"],
  settings: ["mod+,", null],
} satisfies Record<string, Keys>;

export type Shortcut = keyof typeof defaults;
const all = Object.keys(defaults) as Shortcut[];

/** What always does the same too, whatever the user chose. */
export const fixed: Partial<Record<Shortcut, string>> = { reply: "enter", trash: "backspace", undo: "mod+z" };

const changed = computed(() => JSON.parse(ownKeys()) as Partial<Record<Shortcut, Keys>>);
export const keysOf = (what: Shortcut): Keys => changed()[what] ?? defaults[what];

/** The key to name for something: the shortest that works. */
export function keyOf(what: Shortcut): string | undefined {
  const [always, alone] = keysOf(what);
  return (letterKeys() && alone) || (always ?? fixed[what]);
}

/** Whether one is being chosen, so that none does anything meanwhile. */
export const choosing = signal(false);

/** Whether it is a key that types something, without ⌘ or the like. */
export const single = (key: string) => /^(shift\+)?.$/.test(key);

/** Keys that have a use already: in the list, for whoever writes, for a picture, or for every window. */
const taken = [
  ...["j", "k", "shift+j", "shift+k"],
  ...["mod+a", "mod+c", "mod+x", "mod+v", "mod+z", "mod+shift+z", "mod+s"],
  ...["mod+b", "mod+i", "mod+shift+b", "mod+shift+s", "mod+shift+7", "mod+shift+8"],
  ...["mod+w", "mod+0", "mod+=", "mod+shift+=", "mod+-"],
];

/** Whether a key can be given to something. With ⌥ alone one types something else. */
export function free(key: string) {
  if (taken.includes(key) || /\b(up|down|left|right|home|end|enter|tab|escape|space)$/.test(key)) return false;
  if (!single(key) && !/(mod|ctrl|cmd)\+|\bf\d+$/.test(key)) return false;
  try {
    // The system keeps some for itself.
    keymap.bind(key, () => {})();
    return true;
  } catch {
    return false;
  }
}

/** A key that was recorded, as it is written here. */
export function written(stroke: string) {
  const held = stroke.split("+");
  const key = held.pop()!;
  const main = platform.os === "macos" || platform.os === "ios" ? "cmd" : "ctrl";
  return ["mod", "ctrl", "cmd", "alt", "shift"]
    .filter((one) => (one === "mod" ? held.includes(main) : one !== main && held.includes(one)))
    .concat(key)
    .join("+");
}

/**
 * Gives something a key in place of the one of its kind. Whatever had it goes without, and is what this returns. Without
 * a key it takes away the one that is there.
 */
export function assign(what: Shortcut, there: 0 | 1, key: string | null) {
  const at = key ? Number(single(key)) : there;
  const loser = key ? all.find((other) => other !== what && keysOf(other).includes(key)) : undefined;
  const put = (one: Shortcut, key: string | null) => keysOf(one).map((old, i) => (i === at ? key : old));
  const next: Record<string, unknown> = { ...changed(), [what]: put(what, key) };
  if (loser) next[loser] = put(loser, null);
  // Only what differs is kept.
  const own = Object.entries(next).filter(([one, keys]) => String(keys) !== String(defaults[one as Shortcut]));
  setOwnKeys(JSON.stringify(Object.fromEntries(own)));
  return loser;
}
