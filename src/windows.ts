// What is open beside the mail itself.
import { batch, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { Account } from "./native";

/** The app keeps running, and mail keeps coming, with its window closed. */
export const mainOpen = signal(true);

export function showMain() {
  if (mainOpen()) Window.get("main")?.focus();
  else mainOpen.set(true);
}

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

/** The window that signs in to a mail server: for a new account, or again for one that was refused. */
export const signingIn = signal<{ account: Account | null } | null>(null);
