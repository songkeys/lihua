import { expect, test } from "nsh/test";
import { type App, isOpen, placeOf, row, start } from "./start";

const field = "label:Search";
const [plan, signs, boards] = ["Come to Beijing", "Harbour Museum signs: A or B?", "Ferry timetable boards are up"];
const invoice = "Invoice 118";

/** Which of these letters are in the list, once those that were looked for are. */
async function finds(app: App, ...subjects: string[]) {
  const there = () => [plan, signs, boards, invoice].filter((subject) => app.shows(row(subject)));
  await app.waitUntil(() => `${there()}` === `${subjects}`);
}

test("somebody is found by a few letters of their name, and more is asked for of them", async () => {
  const app = await start();
  await app.keyboard.press("mod+f");
  await app.type(field, "invoice mei");
  // From the field the arrows go to who may be meant first.
  await app.keyboard.press("down");
  expect(app.accessibility("label:/^Mei Lin, mei/")?.selected).toBe(true);
  await app.keyboard.press("enter");
  expect(app.value(field)).toBe("invoice ");
  await app.waitFor("text:Nothing found");
  await app.clear(field);
  await finds(app, signs, boards);

  await app.type(field, "ferry");
  await finds(app, signs, boards);
  await app.press("label:From Mei Lin");
  await app.press("text:To Mei Lin");
  await finds(app);
  // With nothing typed Backspace takes away what it was narrowed down by.
  await app.clear(field);
  await app.keyboard.press("backspace");
  expect(app.shows("label:To Mei Lin")).toBe(false);
  expect(app.shows("text:People you write with")).toBe(true);
});

test("after an operator there is all that can follow it", async () => {
  const app = await start();
  await app.keyboard.press("mod+f");
  await app.type(field, "is:");
  expect(app.count("label:/^(Unread|Pinned|Not answered yet|People|Invitations|Updates|Newsletters)$/")).toBe(8);
  await app.type(field, "pin");
  await app.keyboard.press("down");
  await app.keyboard.press("enter");
  await finds(app, signs);
});

test("a search that led to a letter can be begun again", async () => {
  const app = await start();
  await app.keyboard.press("mod+f");
  await app.type(field, "boat");
  await app.keyboard.press("enter");
  expect(isOpen(app, plan)).toBe(true);
  await app.keyboard.press("escape");
  await app.keyboard.press("mod+f");
  await app.press("label:boat");
  await finds(app, plan);
  await app.clear(field);
  await app.type(field, "invoise");
  await app.waitFor("text:No such words. These are for “invoice”");
  await finds(app, invoice);
});

test("the arrows go through what was found, whether or not the open letter has the words", async () => {
  const app = await start();
  const pier = "The pier, with the paper signs";
  const offered = () => app.accessibility("label:/^Find in this email/")?.selected;
  await app.press(row(plan));
  await app.keyboard.press("mod+f");
  await app.type(field, "ferry");
  await finds(app, signs, boards, invoice);
  expect(offered()).toBe(undefined);
  await app.keyboard.press("down");
  // This one has the word, and may be looked through by itself. The way goes on all the same.
  expect([isOpen(app, pier), offered()]).toEqual([true, false]);
  await app.keyboard.press("down");
  expect(isOpen(app, signs)).toBe(true);
  await app.keyboard.press("up");
  await app.keyboard.press("up");
  expect([isOpen(app, pier), offered()]).toEqual([true, true]);
});

test("the open letter is looked through by itself, with those of its conversation that are folded away", async () => {
  const app = await start();
  const inside = "label:Find in this email";
  const isAt = (words: string) => app.accessibility(`label:/^${words}/`)?.selected === true;
  const folded = "text:/^I am looking at flights/";
  await app.press(row(plan));
  await app.keyboard.press("mod+f");
  await app.type(field, "letter");
  await app.waitFor("text:3 found");
  // The same keys again are for this letter alone, and it goes to the first place by itself.
  await app.keyboard.press("mod+f");
  expect(app.value(inside)).toBe("letter");
  await app.waitUntil(() => isAt("I still have your letter"));
  expect(app.shows(folded)).toBe(false);
  await app.keyboard.press("enter");
  expect([isAt("Your letter made my week"), app.shows(folded)]).toEqual([true, true]);
  // After the last place comes the first.
  await app.keyboard.press("down");
  await app.keyboard.press("down");
  expect(isAt("I still have your letter")).toBe(true);
  // And once more they are for all mail.
  await app.keyboard.press("mod+f");
  expect(app.value(field)).toBe("letter");
  await app.waitFor(row("Are you the Li Hua?"));
  await app.keyboard.press("mod+f");
  await app.clear(inside);
  await app.type(inside, "nobody writes this");
  expect(app.shows("text:Nothing found")).toBe(true);
  // Whoever is done with the letter is done with this too.
  await app.keyboard.press("mod+e");
  expect([placeOf(plan), app.shows(inside)]).toEqual(["done", false]);
  // Under a new one that is being written nobody sees what is found in the next.
  await app.keyboard.press("mod+f");
  expect(app.shows(inside)).toBe(true);
  await app.keyboard.press("escape");
  await app.keyboard.press("mod+n");
  await app.keyboard.press("mod+f");
  expect(app.shows(inside)).toBe(false);
});
