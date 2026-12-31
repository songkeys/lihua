// Looking for a letter, and what one that lies open shows.
import { expect, test } from "nsh/test";
import { engine } from "../src/native";
import { isOpen, placeOf, type Request, row, start, statement } from "./start";

test("a link opens in the browser", async () => {
  const app = await start();
  await app.setViewport(1240, 1600);
  await app.keyboard.press("m");
  await app.press(row("[paperboat] Fix the crash when a list is empty (#214)"));
  await app.press("text:View it on Forge");
  expect(app.openedUrls()).toEqual(["https://forge.example/paperboat/pull/214"]);
});

test("a newsletter is as its sender drew it, until its words are asked for", async () => {
  const app = await start();
  await app.press(row("Nobody writes letters any more (they do)"));
  const words = "text:/Tell them about the glove/";
  expect(app.shows(words)).toBe(false);
  for (const [way, shown] of [
    ["Show Words Only", true],
    ["Show as Sent", false],
  ] as const) {
    await app.press("label:More actions");
    await app.press(`role:menuitem[${way}]`);
    expect(app.shows(words)).toBe(shown);
  }
});

test("Space goes down a letter, and from its end or under the pointer on to what came with it", async () => {
  const looks: [names: string[], first: number, place: number][] = [];
  const look = async (names: string[], first: number, _: string, place: number[]) => {
    looks.push([names, first, place.length]);
    return null;
  };
  // The copy that is shown is not made: there is no folder for it here.
  const app = await start(async () => ({}), "macos", { "lihua-native": { "Apps.look": look } });
  const file = "Harbour signs, both options.pdf";
  await app.setViewport(1240, 440);
  await app.press(row("Harbour Museum signs: A or B?"));
  await app.keyboard.press("space");
  expect(looks).toEqual([]);
  for (let i = 0; i < 5 && !looks.length; i++) await app.keyboard.press("space");
  expect(looks).toEqual([[[file], 0, 0]]);
  await app.hover(`label:/^${file}/`);
  await app.keyboard.press("space");
  // It grows out of there.
  expect(looks[1]).toEqual([[file], 0, 4]);
});

test("a file that takes its time comes into no other preview than its own", async () => {
  // It is the first that the user wants to see of its letter, or the second.
  for (const late of [1, 2]) {
    let [fetched, shown] = [0, 0];
    let arrive = () => {};
    const slow = new Promise<object>((resolve) => (arrive = () => resolve({})));
    const native = {
      "Apps.look": async () => (++shown < late ? 0 : null),
      "Apps.lookOn": async () => (shown++, null),
    };
    const answer = ({ do: what }: Request) => (what === "saveFile" && ++fetched === late ? slow : {});
    const app = await start(answer, "macos", { "lihua-native": native });
    await app.press(row("Harbour Museum signs: A or B?"));
    await app.hover("label:/^Harbour signs, both options.pdf/");
    await app.keyboard.press("space");
    await app.keyboard.press("space");
    await app.waitUntil(() => shown === late);
    arrive();
    await app.wait(50);
    expect(shown).toBe(late);
  }
});

test("the page that comes next lies ready, and nobody hears of it before it is opened", async () => {
  const app = await start();
  const pages = () => JSON.stringify(app.layoutTree()).split('"webView"').length - 1;
  const heading = "role:header[The winter paper is here]";
  await app.press(row("Nobody writes letters any more (they do)"));
  await app.waitUntil(() => pages() === 2);
  expect(app.shows(heading)).toBe(false);
  await app.keyboard.press("mod+e");
  expect(app.shows(heading)).toBe(true);
});

test("dates are in the language of the words around them", async () => {
  const app = await start(undefined, "windows");
  await app.press(row("Reading group: Lu Xun"));
  await app.waitFor("text:Accept >> nth=0");
  expect(app.texts().filter((words) => /\p{Script=Han}/u.test(words))).toEqual([]);
});

test("what was looked for is walked through and opened without leaving the field", async () => {
  const app = await start();
  const [plan, ticket] = ["Come to Beijing", "Booked: Beijing South to Hangzhou East"];
  await app.keyboard.press("mod+f");
  await app.type("label:Search", "beijing");
  await app.waitFor(row(ticket));
  // What was open stays until one goes on to what was found.
  await app.keyboard.press("down");
  expect(isOpen(app, plan)).toBe(true);
  await app.keyboard.press("down");
  await app.keyboard.press("enter");
  expect(isOpen(app, ticket)).toBe(true);
  // From here on the keys are for the letter.
  await app.keyboard.press("e");
  expect(placeOf(ticket)).toBe("done");
  expect(app.value("label:Search")).toBe("beijing");
});

test("the list lies still under the pointer, and follows the keys", async () => {
  const app = await start();
  const at = (subject: string) => app.layout(row(subject));
  // The first that is not in full view.
  const [cut] = engine
    .threads({ view: "inbox", account: null, limit: 100 })
    .map(({ subject }) => subject)
    .filter((subject) => at(subject)?.clipped)
    .sort((a, b) => at(a)!.y - at(b)!.y);
  const { y } = at(cut)!;
  await app.press(row(cut));
  expect([isOpen(app, cut), at(cut)!.y]).toEqual([true, y]);
  await app.keyboard.press("up");
  await app.keyboard.press("down");
  expect([isOpen(app, cut), at(cut)!.clipped]).toEqual([true, false]);
});

test("what was deleted is looked for where it lies", async () => {
  const app = await start();
  const [deleted, other] = ["Come to Beijing", "Booked: Beijing South to Hangzhou East"].map(row);
  /** What was looked for comes a moment after the last key. */
  const finds = async (one: string, not: string) => {
    await app.waitUntil(() => app.shows(one) && !app.shows(not));
  };
  await app.press(deleted);
  await app.keyboard.press("backspace");
  await app.press("role:tab[/^Deleted/]");
  await app.keyboard.press("mod+f");
  await app.type("label:Search", "beijing");
  await finds(deleted, other);
  await app.press("label:/ more outside Spam and Deleted$/");
  await finds(other, deleted);

  // Begun anywhere else, or for all mail, a search looks there only as long as one asks for it.
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "beijing");
  await app.press("text:/^Search all mail for/");
  await finds(other, deleted);
  await app.press("role:tab[/^Inbox/]");
  await app.keyboard.press("mod+f");
  await app.type("label:Search", "beijin");
  await app.press("label:1 more in Spam and Deleted");
  await finds(deleted, other);
  await app.type("label:Search", "g");
  await finds(other, deleted);
});

test("whatever a machine sends has a button to leave its list, if it names a way", async () => {
  const app = await start();
  await app.press(row("Out for delivery today"));
  expect(app.shows("label:Unsubscribe")).toBe(true);
  // The menu does not repeat what has a button.
  await app.press("label:More actions");
  expect(app.shows("role:menuitem[Unsubscribe]")).toBe(false);
  await app.keyboard.press("escape");
  await app.press(row(statement()));
  expect(app.shows("label:Unsubscribe")).toBe(false);
});

test("nobody who sends spam learns from Lihua that it is read", async () => {
  const app = await start();
  const newsletter = "Nobody writes letters any more (they do)";
  await app.press(row(newsletter));
  expect(app.shows("label:Unsubscribe")).toBe(true);
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "spam");
  await app.keyboard.press("enter");
  await app.press("role:tab[/^Spam/]");
  expect(isOpen(app, newsletter)).toBe(true);
  expect(app.shows("label:Unsubscribe")).toBe(false);
});
