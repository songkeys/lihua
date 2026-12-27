// What asks the user to a meeting.
import { expect, test } from "nsh/test";
import { advised, said } from "../src/letters";
import { drafts } from "../src/mail";
import { before, deed } from "../src/meetings";
import { engine, type Meeting } from "../src/native";
import { placeOf, row, start } from "./start";

const answers = () => engine.drafts().filter((draft) => draft.answer);

test("an invitation is answered with one press, to whoever asks, and the answer can be taken back", async () => {
  const app = await start();
  const walk = "The pier, with the paper signs";
  const mine = () => answers().find(({ agent }) => !agent);
  await app.press(row(walk));
  await app.press("label:Maybe");
  expect([mine()!.answer, mine()!.state, mine()!.to[0].address]).toEqual([
    "tentative",
    "queued",
    "mei@northlane.example",
  ]);
  expect(placeOf(walk)).toBe("done");
  await app.press("text:Undo");
  expect(mine()).toBe(undefined);
  expect(placeOf(walk)).toBe("inbox");
  expect(app.shows("label:Maybe")).toBe(true);
});

test("what an agent would answer is on the slip, and goes only if the user says the same", async () => {
  const app = await start();
  expect(answers().map(({ state }) => state)).toEqual(["waiting"]);
  await app.press(row("Reading group: Lu Xun"));
  expect(app.shows("text:Claude Code would accept")).toBe(true);
  await app.press("label:Decline");
  expect(answers().map(({ agent, answer, state }) => [agent, answer, state])).toEqual([[null, "declined", "queued"]]);
});

test("what is said to one date of a series is not said to another", async () => {
  await start();
  const [advice] = answers();
  const { thread, messages } = engine.thread(advice.threadId!);
  const asked = { ...engine.thread(thread.id), main: messages[0] };
  const again = { ...asked, main: { ...messages[0], id: "msg_another" } };
  drafts.set([advice]);
  expect([asked, again].map((open) => advised(open)?.answer)).toEqual(["accepted", undefined]);
  drafts.set([{ ...advice, state: "queued" }]);
  expect([asked, again].map(said)).toEqual(["accepted", null]);
});

test("a letter that moves one date of a series is compared with that date", async () => {
  await start();
  const [{ meeting, ...letter }] = engine.thread(answers()[0].threadId!).messages;
  const { start: first, end } = meeting!;
  const week = 7 * 86_400_000;
  const dates = [1, 2, 3].map((weeks) => first + weeks * week);
  const about = (id: string, what: Partial<Meeting>) => ({ ...letter, id, meeting: { ...meeting!, ...what } });
  const letters = [
    about("all", { one: null, repeats: { every: "week", interval: 1, until: null, dates } }),
    about("third", { one: dates[1], start: dates[1] + 3_600_000 }),
    about("fourth", { one: dates[2], start: dates[2] + 3_600_000 }),
  ];
  const was = letters.map((one) => before(one, letters));
  expect(was.map((one) => one && [one.start, one.end - end])).toEqual([
    undefined,
    [dates[1], 2 * week],
    [dates[2], 3 * week],
  ]);
  // Whoever is only asked to single dates is asked anew to each.
  expect(before(letters[2], letters.slice(1))).toBe(undefined);
  expect(deed(letters[2], letters.slice(1))).toBe("invites you");
});
