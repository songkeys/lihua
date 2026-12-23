// What is open beside the mail itself.
import { batch, signal } from "nsh";
import type { Account } from "./native";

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

/** The window that signs in to a mail server: for a new account, or again for one that was refused. */
export const signingIn = signal<{ account: Account | null } | null>(null);
