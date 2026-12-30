// What can be done without the mouse.
import { expect, test } from "nsh/test";
import { isOpen, placeOf, row, start } from "./start";

test("one key goes through the letters, however fast it is pressed", async () => {
  const app = await start();
  await Promise.all([1, 2, 3].map(() => app.keyboard.press("e")));
  const gone = ["Your sign-in code", "Harbour Museum signs: A or B?", "Come to Beijing"];
  expect(gone.map(placeOf)).toEqual(["done", "done", "done"]);
  expect(isOpen(app, "The tabby downstairs")).toBe(true);
});

test("the arrows go through the letters, and Return writes back to the one they came to", async () => {
  const app = await start();
  for (let i = 0; i < 4; i++) await app.keyboard.press("down");
  expect(isOpen(app, "Would you speak in Lisbon?")).toBe(true);
  await app.keyboard.press("up");
  await app.keyboard.press("enter");
  expect(isOpen(app, "The tabby downstairs")).toBe(true);
  expect(app.shows("label:Write…")).toBe(true);
});

test("the keys for the letter in hand leave it alone while the settings lie over it", async () => {
  const app = await start();
  await app.press(row("Come to Beijing"));
  await app.keyboard.press("mod+,");
  await app.keyboard.press("mod+e");
  expect(placeOf("Come to Beijing")).toBe("inbox");
});

test("a page and the settings come to the front, whatever lies over them", async () => {
  const app = await start();
  const inFront = () => ["main", "settings"].find((id) => app.window(id).state()?.focused);
  await app.keyboard.press("mod+,");
  expect(inFront()).toBe("settings");
  await app.keyboard.press("mod+3");
  expect(inFront()).toBe("main");
  await app.keyboard.press("mod+,");
  expect(inFront()).toBe("settings");
});

test("a key can be changed, and is taken from whatever had it", async () => {
  // Only there does a view in this runner hear of keys, as the one does that waits for a new one.
  const app = await start(undefined, "linux");
  await app.press(row("Come to Beijing"));
  await app.keyboard.press("mod+,");
  await app.waitFor("role:tab[Shortcuts]");
  await app.press("role:tab[Shortcuts]");
  await app.press("label:Done, Ctrl+E");
  // What has a use already stays that.
  await app.keyboard.press("mod+c");
  expect(app.shows("label:Done, Ctrl+E")).toBe(true);
  await app.keyboard.press("mod+l");
  expect(app.shows("label:Done, Ctrl+L")).toBe(true);
  expect(app.shows("label:Later, none")).toBe(true);
  await app.keyboard.press("mod+0");
  await app.keyboard.press("mod+e");
  expect(placeOf("Come to Beijing")).toBe("inbox");
  await app.keyboard.press("mod+l");
  expect(placeOf("Come to Beijing")).toBe("done");
});

test("while a menu is open its keys are for the letter that it is about, and nothing else has any", async () => {
  const app = await start();
  await app.press(row("Come to Beijing"));
  await app.rightClick(row("Table manners (urgent)"));
  // None of these is in it: they are what the list and the menu bar have for the letter in hand.
  for (const key of ["r", "j", "mod+e"]) await app.keyboard.press(key);
  expect(app.shows("label:Write…")).toBe(false);
  expect(isOpen(app, "Come to Beijing")).toBe(true);
  await app.keyboard.press("e");
  expect(placeOf("Table manners (urgent)")).toBe("done");
  expect(isOpen(app, "Come to Beijing")).toBe(true);
});

test("what is written stays when a menu over it is left, and nothing under one is pressed", async () => {
  const app = await start();
  await app.press("label:Write");
  await app.rightClick(row("Table manners (urgent)"));
  expect(await app.press(row("Come to Beijing")).catch(String)).toMatch("is covered");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("role:menu"));
  expect(app.shows("label:Send")).toBe(true);
});

test("the list's keys rest while a reply is written", async () => {
  const app = await start();
  await app.press(row("Table manners (urgent)"));
  await app.keyboard.press("r");
  await app.type("label:Write…", "Sit where they tell you to.");
  // The box takes the focus from the letter.
  await app.press("label:Mark as Done after sending");
  await app.keyboard.press("backspace");
  expect(placeOf("Table manners (urgent)")).toBe("inbox");
});

test("the menu bar's keys work while a reply is written", async () => {
  const app = await start();
  await app.press(row("Table manners (urgent)"));
  await app.keyboard.press("r");
  await app.type("label:Write…", "Sit where they tell you to.");
  await app.keyboard.press("mod+n");
  expect(app.shows("label:Subject")).toBe(true);
});

test("the palette goes to Done and leaves the open letter where it is", async () => {
  const app = await start();
  await app.press(row("Table manners (urgent)"));
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "go done");
  await app.keyboard.press("enter");
  expect(app.shows(row("Thank you for the tea"))).toBe(true);
  expect(placeOf("Table manners (urgent)")).toBe("inbox");
});

test("the palette knows what other apps call things, and finds letters", async () => {
  const app = await start();
  await app.press(row("Table manners (urgent)"));
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "archive");
  await app.keyboard.press("enter");
  expect(placeOf("Table manners (urgent)")).toBe("done");
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "invoice 118");
  await app.keyboard.press("enter");
  expect(app.shows("label:Invoice 118")).toBe(true);
});
