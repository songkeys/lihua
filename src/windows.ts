// What is open beside the mail itself.
import { batch, signal } from "nsh";

/** The drawer with what agents did. */
export const activityOpen = signal(false);
export const paletteOpen = signal(false);

export type Section = "general" | "accounts" | "agents" | "shortcuts";
export const settingsOpen = signal(false);
export const section = signal<Section>("general");

export function openSettings(at?: Section) {
  batch(() => {
    if (at) section.set(at);
    settingsOpen.set(true);
  });
}

/** The window that takes a new account in. */
export const addingAccount = signal(false);
