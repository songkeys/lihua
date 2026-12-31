// The colours the app comes in. theme.json has it in blue. In every other one what is blue there is as light, so that
// whatever can be read in one of them can be read in all.
import { platform, setTheme, type Theme } from "nsh";
import theme from "../theme.json";
import { touch } from "../ui/touch";

/** What each is next to the blue: how far it is turned from that, in degrees, and how strong it is. */
const tints = {
  sky: [0, 1],
  lilac: [42, 0.9],
  rose: [100, 0.85],
  amber: [172, 0.8],
  moss: [258, 0.75],
  slate: [0, 0.12],
} as const;
export type Tint = keyof typeof tints;
export const allTints = Object.keys(tints) as Tint[];

type Colors = typeof theme.cssVars.light;
/** The marks of the accounts are all different as they are. */
const inTint = (colors: Colors, tint: Tint) =>
  Object.fromEntries(
    Object.entries(colors).map(([name, color]) => [name, name.startsWith("account") ? color : tinted(color, tint)]),
  ) as Colors;

/** All of its colours, by day and by night. */
export const palette = (tint: Tint) => ({
  light: inTint(theme.cssVars.light, tint),
  dark: inTint(theme.cssVars.dark, tint),
});

/** Phones and tablets set all that is no letter a little larger than computers do, and so does this there. */
const onTouch = {
  "text-xs": "13px",
  "text-xs--line-height": "18px",
  "text-small": "14px",
  "text-small--line-height": "19px",
  "text-sm": "15px",
  "text-sm--line-height": "20px",
  "text-base": "17px",
  "text-base--line-height": "22px",
};

/**
 * A Windows that is not in Chinese itself takes the Chinese characters of one line from two fonts, a Japanese one and
 * what that lacks from another. Its own font still comes first: on a Japanese system that one has them all.
 */
const onWindows = { "font-sans": "system-ui, 'Microsoft YaHei UI', sans-serif" };

/** What theme.json has otherwise than this system needs it. */
export const onThis = touch ? onTouch : platform.os === "windows" ? onWindows : undefined;

export const paint = (tint: Tint) =>
  setTheme({ cssVars: { theme: { ...theme.cssVars.theme, ...onThis }, ...palette(tint) } } satisfies Theme);

/** A colour in another tint, if it is a blue one, by way of OKLCH, where what is turned stays as light as it is. */
export function tinted(color: string, tint: Tint) {
  const [turn, strength] = tints[tint];
  const channel = (at: number) => parseInt(color.slice(at, at + 2), 16) / 255;
  const [r, g, b] = [1, 3, 5].map(channel).map((v) => (v > 0.04045 ? ((v + 0.055) / 1.055) ** 2.4 : v / 12.92));
  // The matrices are Björn Ottosson's: https://bottosson.github.io/posts/oklab/
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const light = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const [x, y] = [
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
  // From cyan to violet the second is negative. Neither done, pinned nor deleted is any of that.
  if (y > -0.0005) return color;
  const hue = Math.atan2(y, x) + (turn * Math.PI) / 180;
  const mixed = (chroma: number) => {
    const [a, b] = [chroma * Math.cos(hue), chroma * Math.sin(hue)];
    const l = (light + 0.3963377774 * a + 0.2158037573 * b) ** 3;
    const m = (light - 0.1055613458 * a - 0.0638541728 * b) ** 3;
    const s = (light - 0.0894841775 * a - 1.291485548 * b) ** 3;
    return [
      4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
      -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
      -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
    ];
  };
  // Not every hue comes that strong at every lightness.
  let chroma = Math.hypot(x, y) * strength;
  while (mixed(chroma).some((v) => v < -0.0005 || v > 1.0005)) chroma *= 0.97;
  const out = mixed(chroma).map((v) => {
    const within = Math.min(Math.max(v, 0), 1);
    return Math.round(255 * (within > 0.0031308 ? 1.055 * within ** (1 / 2.4) - 0.055 : 12.92 * within));
  });
  return `#${out.map((v) => v.toString(16).padStart(2, "0")).join("")}${color.slice(7)}`;
}
