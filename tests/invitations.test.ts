// What asks the user to a meeting.
import { expect, test } from "nsh/test";
import { advised } from "../src/letters";
import { drafts } from "../src/mail";
import { before, deed } from "../src/meetings";
import { engine, type Meeting } from "../src/native";
import { patience, placeOf, row, start } from "./start";

const answers = () => engine.drafts().filter((draft) => draft.answer);

test("an invitation stays where it is once it is answered, and may be answered differently", async () => {
  const app = await start();
  const walk = "The pier, with the paper signs";
  const mine = () =>
    answers()
      .filter(({ agent, state }) => !agent && state !== "sent")
      .map(({ answer, state, to }) => [answer, state, to[0].address]);
  const [maybe, no] = ["tentative", "declined"].map((answer) => [[answer, "queued", "mei@northlane.example"]]);
  await app.press(row(walk));
  await app.press("label:Maybe");
  expect(mine()).toEqual(maybe);
  expect([placeOf(walk), app.shows("text:Answering…")]).toEqual(["inbox", true]);
  // Of what has not left yet only the last counts, and each can be taken back.
  await app.press("label:Decline");
  expect(mine()).toEqual(no);
  await app.press("text:Undo");
  expect(mine()).toEqual(maybe);
  await app.keyboard.press("mod+z");
  expect([mine(), app.shows("text:Will you be there?")]).toEqual([[], true]);

  engine.setSettings({ undoSendSeconds: 0 });
  await app.press("label:Accept");
  await app.waitFor("text:You answered", patience);
  expect([placeOf(walk), app.shows("text:/accepts this invitation/")]).toEqual(["inbox", false]);
});

test("an invitation is still there to be answered after the user wrote back to it", async () => {
  const app = await start();
  engine.setSettings({ undoSendSeconds: 0 });
  const walk = "The pier, with the paper signs";
  await app.press(row(walk));
  await app.keyboard.press("r");
  await app.type("label:Write…", "Shall I bring the paper?");
  await app.keyboard.press("mod+shift+enter");
  await app.waitUntil(() => !app.shows("text:Sending…"), patience);
  await app.press(row("Come to Beijing"));
  await app.press(row(walk));
  expect(app.shows("text:Will you be there?")).toBe(true);
});

test("what an agent would answer is on the slip, and goes only if the user says the same", async () => {
  const app = await start();
  expect(answers().map(({ state }) => state)).toEqual(["waiting"]);
  await app.press(row("Reading group: Lu Xun"));
  expect(app.shows("text:Claude Code would accept")).toBe(true);
  await app.press("label:Decline");
  expect(answers().map(({ agent, answer, state }) => [agent, answer, state])).toEqual([[null, "declined", "queued"]]);
});

test("what an agent advises for one date of a series is not said of another", async () => {
  await start();
  const [advice] = answers();
  const { thread, messages } = engine.thread(advice.threadId!);
  const asked = { ...engine.thread(thread.id), main: messages[0] };
  const again = { ...asked, main: { ...messages[0], id: "msg_another" } };
  drafts.set([advice]);
  expect([asked, again].map((open) => advised(open)?.answer)).toEqual(["accepted", undefined]);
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
