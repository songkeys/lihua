import { colorScheme, platform, token } from "nsh";

/**
 * What floats over letters that go on under it. iOS has glass of its own, and what is painted on that hides it. On
 * Android it is solid: to show a page through glass, the system draws all of it into one picture, and a long letter is
 * too long for that.
 */
export const glass =
  platform.os === "android"
    ? "bg-popover-solid shadow-lg ring-1 ring-border"
    : platform.os === "ios" && parseFloat(platform.version) >= 26
      ? "glass backdrop-blur-xl"
      : "glass bg-popover backdrop-blur-xl shadow-lg ring-1 ring-border";

/** What it is tinted with, for the words on it to be read over letters of every color. */
export const inGlass = () => ({
  glassTintColor: colorScheme() === "dark" ? `${token("background").slice(0, 7)}b3` : "#ffffff66",
});
