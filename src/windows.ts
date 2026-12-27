// What is open beside the mail itself.
import { batch, signal } from "nsh";
import { Window } from "nsh/desktop";

/** The app keeps running, and mail keeps coming, with its window closed. */
export const mainOpen = signal(true);

export function showMain() {
  if (mainOpen()) Window.get("main")?.focus();
  else mainOpen.set(true);
}

export const paletteOpen = signal(false);

export type Section = "general" | "accounts" | "devices" | "agents" | "swipes" | "shortcuts";
export const settingsOpen = signal(false);
export const section = signal<Section>("general");
/** Whether the user is in the settings, which may lie over the mail, so that what is said has to be said there. */
export const inSettings = signal(false);

export function openSettings(at?: Section) {
  batch(() => {
    if (at) section.set(at);
    settingsOpen.set(true);
    inSettings.set(true);
  });
  // They may have been open already, behind the mail.
  Window.get("settings")?.focus();
}
