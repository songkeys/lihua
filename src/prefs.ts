// How the app looks, speaks and behaves on this machine. What concerns the mail is in
// the engine's settings, where the command line sees it too.
import { batch, setColorScheme, setFontScale, signal, Storage } from "nsh";
import { Application } from "nsh/desktop";
import { setLocale } from "nsh/i18n";
import { complain } from "../ui/Toast";
import { touch } from "../ui/touch";
import { onThis, paint, type Tint } from "./colors";

const chosen = new Map<string, (value: string | null) => void>();
/** Whether what the user chooses is kept. */
let lasting = true;

/** Something the user chooses, kept on this machine. */
function choice<T extends string>(name: string, first: T, apply: (to: T) => void = () => {}) {
  const now = signal<T>(first);
  const take = (to: T) =>
    batch(() => {
      now.set(to);
      apply(to);
    });
  chosen.set(name, (value) => {
    if (value) take(value as T);
    else if (now() !== first) take(first);
  });
  return [
    now,
    (to: T) => {
      take(to);
      if (lasting) void Storage.setItem(name, to);
    },
  ] as const;
}

/** The same for what is on or off. */
function option(name: string, first: boolean) {
  const [now, set] = choice<"yes" | "no">(name, first ? "yes" : "no");
  return [() => now() === "yes", (on: boolean) => set(on ? "yes" : "no")] as const;
}

export type Appearance = "system" | "light" | "dark";
export const [appearance, setAppearance] = choice<Appearance>("appearance", "system", setColorScheme);

export const [tint, setTint] = choice<Tint>("tint", "sky", paint);

/** How the system is told of each language. Of "zh" alone, Linux and Windows make Japanese characters. */
const tags = { system: null, en: "en", zh: "zh-CN" };
export type Language = keyof typeof tags;
export const [language, setLanguage] = choice<Language>("language", "system", (to) => setLocale(tags[to]));

/** How large all text is, against how it is drawn. Phones have a size for all apps, which is the usual one there. */
export const textSizes = { small: 0.9, usual: 1, large: 1.15, larger: 1.3 };
export type TextSize = keyof typeof textSizes;
export const [textSize, setTextSize] = choice<TextSize>("textSize", "usual", (to) =>
  setFontScale(touch && to === "usual" ? "system" : textSizes[to]),
);
/** One step larger, or smaller. */
export function resizeText(by: 1 | -1) {
  const all = Object.keys(textSizes) as TextSize[];
  setTextSize(all[all.indexOf(textSize()) + by] ?? textSize());
}

/** Whether an answer also settles the letter it is for. */
export const [settles, setSettles] = option("settles", true);

/** The share of the room that a letter keeps while it is answered, once the user moved the edge between the two. */
export const [letterKeeps, setLetterKeeps] = choice<string>("letterKeeps", "");

/** Whether a letter on the keyboard does something by itself, as in “e” for Done. */
export const [letterKeys, setLetterKeys] = option("letterKeys", false);

/** The keys that the user chose, as `shortcuts.ts` writes them. */
export const [ownKeys, setOwnKeys] = choice<string>("shortcuts", "{}");

/** What becomes of a letter in the list that is pushed to a side: a little way, and further on. */
export type Push = "done" | "later" | "read" | "pin" | "folder" | "trash" | "spam" | "none";
export const swipes = {
  right: choice<Push>("swipe.right", "done"),
  "right.far": choice<Push>("swipe.right.far", "read"),
  left: choice<Push>("swipe.left", "pin"),
  "left.far": choice<Push>("swipe.left.far", "trash"),
};

/** Whether the user has heard what Done does to a letter in the mailbox it came from. */
export const [heardOfDone, setHeardOfDone] = option("heardOfDone", false);

/** When the user last looked at what the assistants did. */
export const [lookedAt, setLookedAt] = choice<string>("lookedAt", "0");

/** What the user looked for last, as `search.ts` writes it. */
export const [searches, setSearches] = choice<string>("searches", "[]");

/** The assistant that the user handed letters to last. */
export const [helper, setHelper] = choice<string>("helper", "");

/** Whether Lihua gets new versions of itself. */
export const [updatesItself, setUpdatesItself] = option("updates", true);

/** Whether the system opens Lihua when the user logs in. The system keeps this, and has a setting for it too. */
export const atLogin = signal(false);
export const readAtLogin = async () => atLogin.set(await Application.launchAtLogin());

export const setAtLogin = (on: boolean) =>
  Application.setLaunchAtLogin(on)
    .catch((error: Error) => complain(error.message))
    .then(readAtLogin);

/** Whether Lihua stays in the tray once its window is closed, where there is one, and whether the user has heard of it. */
export const [inTray, setInTray] = option("inTray", true);
export const [heardOfTray, setHeardOfTray] = option("heardOfTray", false);

/** Puts back what the user chose, before anything shows. */
export const loadPrefs = () => {
  lasting = true;
  // The colour is only set by itself where one was chosen.
  if (onThis) paint(tint());
  return Promise.all([...chosen].map(async ([name, take]) => take(await Storage.getItem(name))));
};

/** Has what is chosen from now on only hold until that. */
export const onlyTry = () => void (lasting = false);
