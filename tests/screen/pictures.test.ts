// Pictures as large as they are, which the headless runner cannot tell.
import { expect, open, test } from "nsh/test";
import { readFile } from "fs/promises";
import { fileURLToPath } from "url";

const letter = "label:/, The tabby downstairs, / >> nth=0";
async function start(height = 800) {
  const app = await open("../../App.tsx", { width: 1240, height, storage: { letterKeys: "yes", language: "en" } });
  // Which the second test finds already there.
  const samples = "label:Try with Sample Emails";
  await app.waitUntil(() => app.shows(samples) || app.shows(letter), { timeout: 20_000 });
  if (app.shows(samples)) await app.press(samples);
  await app.waitFor(letter, { timeout: 20_000 });
  return app;
}

test("a picture is looked at without leaving the app, and the letter under it is safe from the keys", async () => {
  const app = await start();
  await app.press(letter);
  const picture = "label:A tabby cat on a wall >> nth=0";
  await app.waitFor(picture);
  // It is no more than a sign among the words until it is known how large it is.
  await app.waitUntil(() => app.layout(picture)!.height > 48);
  const isOut = () => app.shows("role:dialog[Picture]");
  await app.press(picture);
  await app.waitUntil(isOut);
  for (const key of ["mod+e", "e", "backspace"]) await app.keyboard.press(key);
  await app.keyboard.press("escape");
  await app.waitUntil(() => !isOut());
  expect(app.accessibility(letter)?.selected).toBe(true);
  // It does not stay either when something else comes to lie under it.
  await app.wait(500);
  await app.press(picture);
  await app.waitUntil(isOut);
  await app.keyboard.press("mod+n");
  await app.waitUntil(() => !isOut());
});

test("a picture that is picked stands in the text, and what can be done with it stays in view", async () => {
  const app = await start(560);
  const cat = fileURLToPath(new URL("../../crates/lihua-core/sample/cat.png", import.meta.url));
  app.onPick(async () => [{ name: "cat.png", type: "image/png", data: await readFile(cat) }]);
  await app.keyboard.press("mod+n");
  await app.type("label:Write…", "Look:");
  await app.press("label:Text Style");
  await app.press("label:Picture…");
  const picture = "label:cat.png";
  await app.waitFor(picture);
  await app.press(picture);
  const above = () => app.layout(picture)!.y - app.layout("label:Small")!.y;
  // The sheet follows to the line under it, and so low a window does not show all of it then.
  await app.waitUntil(() => above() < 0);
  expect(app.layout("label:Small")!.clipped).toBe(false);
  await app.scroll(picture, -400);
  await app.waitUntil(() => above() > 0);
  await app.press("label:Small");
  await app.waitUntil(() => app.layout(picture)!.width === 187 && above() > 0);
  await app.drag("label:Width", { x: 113, y: 0 });
  await app.waitUntil(() => app.layout(picture)!.width === 300);
});
