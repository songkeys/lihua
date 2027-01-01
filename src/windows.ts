// What is open beside the mail itself.
import { batch, computed, platform, signal, windowSize } from "nsh";
import { currentWindow, focusedWindow, Window } from "nsh/desktop";
import { touch } from "../ui/touch";
import { TOP } from "./desk";

/** The name of the window that a view is in, for it to ask as it is made. Off the computers there is only one. */
export const windowHere = () => (touch ? "main" : currentWindow().id);

/** How large that window is. The app itself only knows it of the first one. */
export function sizeHere() {
  if (windowHere() === "main") return windowSize;
  const window = currentWindow();
  return () => window.state()?.contentBounds.size ?? windowSize();
}

/** The top of a window with letters in it, whose buttons begin at `x` on a Mac. */
export const topBar = (x: number) =>
  ({
    style: "hidden",
    // Windows makes them as high as the bar, and has none that are higher than this.
    ...(platform.os === "windows" ? { height: 48 } : { height: TOP, controlsOffset: { x, y: 19 } }),
  }) as const;

/** The window that the user is in, or that they were in last while they are in another app. */
export const front = computed<string>((last = "main") => focusedWindow()?.id ?? (Window.get(last) ? last : "main"));

/** The first name for a window of a kind that is not taken. It opens where the user had the last one of that name. */
export function nameFor(kind: string, taken: string[]) {
  let at = 1;
  while (taken.includes(`${kind} ${at}`)) at++;
  return `${kind} ${at}`;
}

/** The app keeps running, and mail keeps coming, with its window closed. */
export const mainOpen = signal(true);

/** Brings the mail to the front. Off the computers there is only one window, and the settings lie over it. */
export function showMain() {
  if (touch) closeSettings();
  else if (mainOpen()) Window.get("main")?.focus();
  else mainOpen.set(true);
}

/** The small window over all other apps, which shows what assistants are about to send. */
export const FLOAT = "float";
/** Whether there can be one. On Linux many desktops let no app lie over the others. */
export const floats = platform.desktop && platform.os !== "linux";

export const paletteOpen = signal(false);

export type Section =
  "general" | "accounts" | "senders" | "signatures" | "devices" | "agents" | "swipes" | "shortcuts" | "devtools";
export const settingsOpen = signal(false);
export const section = signal<Section>("general");
/** Whether the user is in the settings, which may lie over the mail, so that what is said has to be said there. */
export const inSettings = () => (touch ? settingsOpen() : front() === "settings");

export function openSettings(at?: Section) {
  batch(() => {
    if (at) section.set(at);
    settingsOpen.set(true);
  });
  // They may have been open already, behind the mail.
  Window.get("settings")?.focus();
}

export const closeSettings = () => settingsOpen.set(false);
