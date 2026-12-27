import { expect, test } from "nsh/test";
import { type App, isOpen, row, start } from "./start";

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
