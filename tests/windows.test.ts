// What lies in a window of its own, and how a letter shares the main one with its answer.
import { expect, test } from "nsh/test";
import { type App, isOpen, patience, placeOf, row, start } from "./start";

const letter = "Table manners (urgent)";
const words = "Sit where they tell you to.";
const [museum, talk, cat] = ["Harbour Museum signs: A or B?", "Would you speak in Lisbon?", "The tabby downstairs"];

async function begin(app: App) {
  await app.press(row(letter));
  await app.keyboard.press("r");
  await app.type("label:Write…", words);
}

test("the edge between a letter and its answer is moved for the next answer too", async () => {
  const app = await start();
  const edge = "role:splitter";
  const at = () => app.layout(edge)!.y;
  await app.press(row(museum));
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

test("an answer goes on in a window of its own, whatever is open in the main one", async () => {
  const app = await start();
  await begin(app);
  await app.press("label:Open in New Window");
  expect(app.windowIds()).toEqual(["main", "letter 1"]);
  // It lies beside the main window, where the letter is seen whole again and tells of it.
  const [main, own] = ["main", "letter 1"].map((id) => app.window(id).state()!.bounds);
  expect(own.origin.x).toBeGreaterThan(main.origin.x + main.size.width);
  await app.waitFor("label:/^Draft, Sit where /", patience);
  expect(app.count("label:Write…")).toBe(1);

  // What is looked for in another letter meanwhile is there still, and so is that letter.
  const field = "label:Find in this email";
  await app.press(row(talk));
  await app.keyboard.press("mod+f");
  await app.type("label:Search", "Suzhou");
  await app.keyboard.press("mod+f");
  await app.press("label:Send");
  expect([app.windowIds(), placeOf(letter), app.value(field)]).toEqual([["main"], "done", "Suzhou"]);
  await app.press("text:Undo");
  expect([app.windowIds(), app.value("label:Write…")]).toEqual([["main", "letter 1"], words]);
  expect([placeOf(letter), app.value(field)]).toEqual(["inbox", "Suzhou"]);
});

test("what lies in a window of its own is kept with that closed, and goes on in the main one", async () => {
  const app = await start();
  await begin(app);
  await app.keyboard.press("mod+o");
  await app.window("letter 1").pressClose();
  expect(app.windowIds()).toEqual(["main"]);
  await app.press("label:Continue >> nth=0");
  expect(app.value("label:Write…")).toBe(words);

  await app.keyboard.press("mod+n");
  await app.type("label:Subject", "Chopsticks");
  await app.keyboard.press("mod+o");
  expect(app.windowIds()).toEqual(["main", "letter 1"]);
  await app.window("letter 1").pressClose();
  await app.waitFor("text:Draft saved", patience);
  await app.press("text:Continue");
  expect(app.value("label:Subject")).toBe("Chopsticks");
});

/** Clicks twice. The clock stands still meanwhile: these steps take longer than a hand does. */
async function twice(app: App, what: string) {
  app.clock!.pause();
  await app.press(what);
  await app.press(what);
  app.clock!.resume();
}

test("a letter that is clicked twice has a window of its own, and the main one is as it was before", async () => {
  const app = await start();
  await app.press(row(museum));
  await twice(app, row(letter));
  expect([app.windowIds(), isOpen(app, museum)]).toEqual([["main", "mail 1"], true]);

  // It is answered there. With that sent it is done with, and its window closes.
  await app.keyboard.press("r");
  await app.type("label:Write…", words);
  await app.press("label:Send");
  expect([app.windowIds(), placeOf(letter), isOpen(app, museum)]).toEqual([["main"], "done", true]);
  await app.press("text:Undo");
  expect([app.windowIds(), placeOf(letter), app.value("label:Write…")]).toEqual([["main", "mail 1"], "inbox", words]);

  // Escape puts away the answer, and then the letter.
  await app.keyboard.press("escape");
  expect(app.windowIds()).toEqual(["main", "mail 1"]);
  await app.keyboard.press("escape");
  expect([app.windowIds(), isOpen(app, museum)]).toEqual([["main"], true]);

  // What was open there need not be among what is in the list.
  await app.keyboard.press("mod+f");
  await app.type("label:Search", "Suzhou");
  await twice(app, row(talk));
  expect([museum, talk].map((one) => app.count(`role:header[${one}]`))).toEqual([1, 1]);
});

test("keys, menus and questions are for the letter in the window in front", async () => {
  const app = await start();
  const week = "label:/^Next week/";
  await app.press(row(museum));
  await twice(app, row(letter));
  await app.keyboard.press("h");
  expect(app.shows(week)).toBe(true);
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows(week));
  await app.rightClick(row(talk));
  await app.press("role:menuitem[Open in New Window]");
  expect(app.windowIds()).toEqual(["main", "mail 1", "mail 2"]);
  // The settings are for no letter, and keep none from its keys once they lie behind it.
  await app.keyboard.press("mod+,");
  await app.keyboard.press("mod+e");
  expect([museum, letter, talk].map(placeOf)).toEqual(["inbox", "inbox", "inbox"]);
  await app.press("label:Pin >> nth=1");
  await app.keyboard.press("mod+e");
  expect([app.windowIds(), placeOf(talk)]).toEqual([["main", "mail 1", "settings"], "done"]);
  await app.window("settings").pressClose();
  await app.press(row(cat));
  await app.keyboard.press("e");
  expect([app.windowIds(), placeOf(cat), placeOf(letter)]).toEqual([["main", "mail 1"], "done", "inbox"]);
});

test("a draft is clicked twice too, whoever wrote it", async () => {
  const app = await start();
  await app.keyboard.press("mod+n");
  await app.type("label:Subject", "Chopsticks");
  await app.keyboard.press("escape");
  await app.waitFor("text:Draft saved", patience);
  await app.press("role:tab[/^Drafts/]");
  await twice(app, "label:/Chopsticks/ >> nth=0");
  expect([app.windowIds(), app.value("label:Subject")]).toEqual([["main", "letter 1"], "Chopsticks"]);
  // What an assistant wrote lies there under the letter that it answers.
  const why = "text:/You offered him the sofa yourself/";
  expect(app.shows(why)).toBe(false);
  await twice(app, "label:/Tom Whitfield/ >> nth=0");
  expect([app.windowIds(), app.shows(why)]).toEqual([["main", "letter 1", "mail 1"], true]);
  // The main window can have it out as well. What the user writes themselves is in one of the two.
  await app.wait(1000);
  await app.press("label:/Tom Whitfield/ >> nth=0");
  expect(app.count(why)).toBe(2);
  await app.press("Write my own >> nth=1");
  expect(app.count("label:Write…")).toBe(2);
});
