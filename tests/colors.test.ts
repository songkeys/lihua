// The colours the app comes in: whatever can be read in blue can be read in all of them.
import { expect, test } from "nsh/test";
import { allTints, palette } from "../src/colors";
import { start } from "./start";

const channels = (color: string) => [1, 3, 5].map((at) => parseInt(color.slice(at, at + 2), 16) / 255);
const luminance = (color: string) => {
  const [r, g, b] = channels(color).map((v) => (v > 0.04045 ? ((v + 0.055) / 1.055) ** 2.4 : v / 12.92));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const contrast = (...pair: [string, string]) => {
  const [dark, light] = pair.map(luminance).sort((a, b) => a - b);
  return (light + 0.05) / (dark + 0.05);
};

test("words are read as well in every tint, by day and by night", () => {
  const read = [
    ["foreground", "desk", "paper", "paper-low", "background", "well"],
    ["muted-foreground", "desk", "paper", "paper-low", "background", "well"],
    ["faint", "desk", "paper", "paper-low", "background"],
    ["aside", "desk", "popover-solid"],
    ["blue-ink", "blue", "blue-low"],
    ["primary", "paper", "paper-low", "desk"],
    ["primary-foreground", "primary"],
    ["note-foreground", "note"],
    ["note-action", "note"],
    ["destructive", "paper", "blue", "desk"],
    ["done", "paper", "desk"],
    ["pin", "paper", "desk"],
  ] as const;
  const pale: string[] = [];
  for (const tint of allTints)
    for (const [when, colors] of Object.entries(palette(tint)))
      for (const [ink, ...grounds] of read)
        for (const ground of grounds) {
          const by = contrast(colors[ink], colors[ground]);
          if (by < 4.5) pale.push(`${tint} ${when}: ${ink} on ${ground} ${by.toFixed(2)}`);
        }
  expect(pale).toEqual([]);
});

test("the colours stay where they are, whichever is chosen", async () => {
  const app = await start();
  await app.keyboard.press("mod+,");
  const names = ["Sky", "Lilac", "Rose", "Amber", "Moss", "Slate"];
  const places = () => names.map((name) => app.layout(`label:${name}`)!.x);
  const before = places();
  for (const name of names) {
    await app.press(`label:${name}`);
    expect(places()).toEqual(before);
  }
});
