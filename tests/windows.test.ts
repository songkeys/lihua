// What lies in a window of its own, and how a letter shares the main one with its answer.
import { expect, test } from "nsh/test";
import { type App, patience, placeOf, row, start } from "./start";

const letter = "Table manners (urgent)";
const words = "Sit where they tell you to.";

async function begin(app: App) {
  await app.press(row(letter));
  await app.keyboard.press("r");
  await app.type("label:Write…", words);
}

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
  await app.press(row("Would you speak in Lisbon?"));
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
