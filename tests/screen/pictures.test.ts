// A picture that is taken out of its letter. The headless runner cannot tell how large one is.
import { expect, open, test } from "nsh/test";

test("a picture is looked at without leaving the app, and the letter under it is safe from the keys", async () => {
  const app = await open("../../App.tsx", { width: 1240, height: 800, storage: { letterKeys: "yes", language: "en" } });
  const patience = { timeout: 20_000 };
  await app.waitFor("label:Try with Sample Emails", patience);
  await app.press("Try with Sample Emails");
  const letter = "label:/, The tabby downstairs, / >> nth=0";
  await app.waitFor(letter, patience);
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
