// What is open beside the mail itself.
import { signal } from "nsh";

/** The drawer with what agents did. */
export const activityOpen = signal(false);
export const paletteOpen = signal(false);
export const laterOpen = signal(false);

export function openSettings() {}
