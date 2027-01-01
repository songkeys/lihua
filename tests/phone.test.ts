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

test("a phone has a button to leave a list as well, under the subject", async () => {
  const app = await start(undefined, "iphone");
  await app.press(row("Out for delivery today"));
  // The next letter lies ready behind it.
  await app.press("label:Out for delivery today >> label:Unsubscribe");
  await app.waitFor("text:Unsubscribed");
});

test("a phone has the word to empty a page beside the one to pick letters there", async () => {
  const app = await start(undefined, "iphone");
  await app.press(row(LETTER));
  await app.press("role:toolbar >> label:Delete");
  // The next letter is open now.
  await app.press("label:Back");
  await app.press("role:tab[More]");
  await app.press("label:Deleted");
  app.onDialog(() => "Delete for Good");
  await app.press("label:Empty…");
  await app.waitFor("text:Nothing deleted");
  expect(placeOf(LETTER)).toBe(undefined);
  expect(app.shows("label:Empty…")).toBe(false);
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
  // Somebody may have looked for the words in that letter alone before.
  const within = async () => {
    await app.press("label:More actions");
    await app.press("label:Find in This Email");
    await app.press("label:Close");
    await app.back();
  };
  for (const back of [() => app.press("label:Back"), () => app.back(), within]) {
    await app.press(row(LETTER));
    await app.waitFor("role:button[Reply]");
    await back();
    expect(app.shows("role:button[Reply]")).toBe(false);
    expect(app.shows("text:Search")).toBe(true);
  }
  await app.back();
  await app.waitFor(row("Come to Beijing"));
});

test("a tablet with a keyboard goes by its keys as a computer does", async () => {
  const printed: string[] = [];
  const native = { "Apps.print": async (_: string, title: string) => void printed.push(title) };
  const app = await start(undefined, "pixel", { "lihua-native": native });
  await app.setViewport(1280, 800);
  await app.keyboard.press("mod+3");
  expect(app.accessibility("role:tab[Done]")?.selected).toBe(true);
  await app.keyboard.press("mod+1");
  await app.press(row(LETTER));
  await app.keyboard.press("mod+p");
  expect(printed).toEqual([LETTER]);
  // They are for what lies on top.
  await app.keyboard.press("mod+,");
  await app.keyboard.press("backspace");
  expect(placeOf(LETTER)).toBe("inbox");
  await app.keyboard.press("escape");
  expect(app.shows("role:dialog[Settings]")).toBe(false);
  // Those that lead elsewhere work while something is being written too.
  await app.keyboard.press("mod+r");
  await app.keyboard.press("mod+n");
  expect(app.shows("text:New email")).toBe(true);
  await app.keyboard.press("escape");
  await app.keyboard.press("mod+f");
  await app.type("label:Search", "lisbon");
  await app.waitFor("text:/Lisbon/");
  await app.keyboard.press("down");
  expect(isOpen(app, "Would you speak in Lisbon?")).toBe(true);
});

test("on a phone Backspace takes back whoever was chosen last, but not while one deletes what was typed", async () => {
  const app = await start(undefined, "iphone");
  const there = () => ["Tom Whitfield", "Mei Lin"].filter((name) => app.shows(`label:/^${name}, /`));
  await app.press("label:Write");
  for (const name of ["tom", "mei l"]) {
    await app.type("label:To", name);
    await app.submit("label:To");
  }
  await app.type("label:To", "xy");
  // As it comes from a key that is held: again and again.
  for (let times = 0; times < 6; times++) await app.keyboard.press("backspace");
  expect([app.value("label:To"), ...there()]).toEqual(["", "Tom Whitfield", "Mei Lin"]);
  await app.wait(500);
  await app.keyboard.press("backspace");
  expect(there()).toEqual(["Tom Whitfield"]);
});

test("people and letters are found by what the iPhone's Pinyin is still at, with thin spaces in it", async () => {
  const app = await start(undefined, "iphone");
  await app.press("label:Write");
  await app.type("label:To", "to\u2006m");
  await app.submit("label:To");
  expect(app.shows("label:/^Tom Whitfield, /")).toBe(true);
  await app.press("label:Close");
  await app.press("label:Search");
  await app.type("label:Search", "to\u2006m");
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
  // A finger moves the edge between the letter and what is written to it, too.
  await app.press("role:button[Reply]");
  const edge = () => app.layout("role:splitter")!.y;
  const before = edge();
  await app.drag("role:splitter", { y: -80 });
  expect(edge()).toBe(before - 80);
  await app.press("role:button[Close]");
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
