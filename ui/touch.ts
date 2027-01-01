import { platform } from "nsh";

/** Whether fingers do what a pointer does elsewhere. They need more room, and have nothing to hover with. */
export const touch = !platform.desktop;

/** What this device looks like, next to a server or to others. */
export const DEVICE = touch ? "smartphone" : "laptop";

/** What a phone has to know about what is written somewhere: which keys that takes, and what it may fill in by itself. */
export const keys = {
  address: { keyboardType: "email-address", autoCapitalize: "none", autoComplete: "email" },
  password: { autoCapitalize: "none", autoComplete: "current-password" },
  name: { autoCapitalize: "words", autoComplete: "name" },
  server: { keyboardType: "url", autoCapitalize: "none", autoComplete: "url" },
  number: { keyboardType: "number-pad" },
  code: { autoCapitalize: "none" },
  search: { returnKeyType: "search", autoCapitalize: "none", autoCorrect: false },
} as const;

/** The words of what stands in rows to be chosen. */
export const rowText = touch ? "text-base" : "text-sm";
