// How a letter shares its window with the answer to it.
import { expect, test } from "nsh/test";
import { row, start } from "./start";

test("the edge between a letter and its answer is moved for the next answer too", async () => {
  const app = await start();
  const edge = "role:splitter";
  const at = () => app.layout(edge)!.y;
  await app.press(row("Harbour Museum signs: A or B?"));
  await app.keyboard.press("r");
  const first = at();
  await app.drag(edge, { y: -120 });
  expect(at()).toBe(first - 120);
  await app.press(row("Come to Beijing"));
  await app.keyboard.press("r");
  await app.press("Write my own");
  expect(at()).toBe(first - 120);
  // Of both there is always something to be seen.
  await app.drag(edge, { y: 800 });
  expect(app.shows("label:Send")).toBe(true);
  await app.press(edge);
  await app.press(edge);
  expect(at()).toBe(first);
});
