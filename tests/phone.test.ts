// The app on phones and tablets: one thing at a time, or both side by side with a dock under each.
import { expect, test } from "nsh/test";
import { isOpen, placeOf, row, start } from "./start";

const LETTER = "Table manners (urgent)";

test("on a phone a letter lies over the list, and what was picked there is dealt with together", async () => {
  const app = await start(undefined, "iphone");
  await app.press(row(LETTER));
  expect(app.shows("role:toolbar >> label:Back")).toBe(true);
  await app.press("label:Back");
  await app.waitFor("label:Select");
  await app.press("label:Select");
  await app.press(row(LETTER));
  await app.press(row("Come to Beijing"));
  await app.press("role:toolbar >> label:Done");
  expect([LETTER, "Come to Beijing"].map(placeOf)).toEqual(["done", "done"]);
});

test("Android's button for going back leaves what is open, then the page, and only then the app", async () => {
  const app = await start(undefined, "pixel");
  await app.press("role:tab[Done]");
  await app.press("label:Select");
  await app.back();
  expect(app.shows("label:Select")).toBe(true);
  expect(app.shows(row(LETTER))).toBe(false);
  await app.back();
  await app.press(row(LETTER));
  await app.back();
  await app.waitFor("label:Select");
  await expect(app.back()).rejects.toMatchObject({ code: "ERR_NSH_TEST_NO_BACK" });
});

test("the way back from a letter that was found leads to what was found, where it can be opened again", async () => {
  const app = await start(undefined, "pixel");
  await app.press("role:tab[Search]");
  await app.type("label:Search", "manners");
  await app.waitFor("text:/manners/");
  for (const back of [() => app.press("label:Back"), () => app.back()]) {
    await app.press(row(LETTER));
    await app.waitFor("role:button[Reply]");
    await back();
    expect(app.shows("role:button[Reply]")).toBe(false);
    expect(app.shows("text:Search")).toBe(true);
  }
  await app.back();
  await app.waitFor(row("Come to Beijing"));
});

test("a phone that lies on its side leaves room to write", async () => {
  const app = await start(undefined, "pixel");
  await app.setViewport(923, 411);
  await app.press(row(LETTER));
  await app.press("role:button[Reply]");
  await app.setKeyboardHeight(200);
  const [to, send, text] = ["label:/^To /", "label:Send", "label:Write…"].map((it) => app.layout(it)!);
  // What there is to press stands beside whom it is to, and three lines fit between that and the keyboard.
  expect(send.y).toBeLessThan(to.y + to.height);
  expect(text.y + 3 * 24).toBeLessThan(411 - 200);
});

test("on a tablet the list stays beside the letter and goes on with it", async () => {
  const app = await start(undefined, "ipad");
  await app.press(row(LETTER));
  expect(isOpen(app, LETTER)).toBe(true);
  await app.press("role:toolbar >> label:Done");
  expect(placeOf(LETTER)).toBe("done");
  expect(isOpen(app, "Invoice 118")).toBe(true);
});

test("what is written on a phone that folds goes on when that is opened, and nothing lies over its fold", async () => {
  const app = await start(undefined, "duo");
  await app.press(row(LETTER));
  await app.press("role:button[Reply]");
  await app.type("label:Write…", "Sit where they tell you to.");
  await app.setViewport(951, 669);
  expect(isOpen(app, LETTER)).toBe(true);
  expect(app.value("label:Write…")).toBe("Sit where they tell you to.");

  const fold = { x: 455, width: 40 };
  const bounds = { origin: { x: fold.x, y: 0 }, size: { width: fold.width, height: 669 } };
  await app.setReservedRegions([{ kind: "division", bounds }]);
  const [listed, open] = [row(LETTER), `label:${LETTER}`].map((it) => app.layout(it)!);
  expect(listed.x + listed.width).toBeLessThanOrEqual(fold.x);
  expect(open.x).toBeGreaterThanOrEqual(fold.x + fold.width);
});
