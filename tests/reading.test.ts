// Looking for a letter, and what one that lies open shows.
import { expect, test } from "nsh/test";
import { readdir } from "fs/promises";
import { engine } from "../src/native";
import { isOpen, patience, placeOf, type Request, row, start, statement } from "./start";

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
    await app.waitUntil(() => fetched === late);
    await app.keyboard.press("space");
    await app.waitUntil(() => shown === late);
    arrive();
    await app.wait(50);
    expect(shown).toBe(late);
  }
});

test("all files of a letter are saved at once: into a folder, or among the downloads of a phone", async () => {
  const proofs = row("Proofs for the timetable boards");
  let folder = "";
  const mac = await start(undefined, "macos", { "nsh/desktop": { "FileDialog.openFolder": async () => folder } });
  await mac.press("role:tab[Done]");
  await mac.press(row("Ferry timetable boards are up"));
  expect(mac.shows("text:Save All…")).toBe(false);
  await mac.press(proofs);
  const done = engine.threads({ view: "done", account: null, limit: 100 });
  const [{ attachments }] = engine.thread(done.find(({ address }) => address.startsWith("jonas"))!.id).messages;
  // It lies in the sample mailbox, and goes with that.
  folder = attachments[0].path!.replace(/files.*/, "saved");
  await mac.press("text:Save All…");
  await mac.waitFor("text:Saved", patience);
  const files = await readdir(folder);
  expect(files.sort()).toEqual(attachments.map(({ name }) => name).sort());
  await mac.clock!.fastForward(2000);
  expect(mac.shows("text:Save All…")).toBe(true);

  const kept: string[] = [];
  const keepAll = async (paths: string[]) => void kept.push(...paths.map((path) => path.split("/").at(-1)!));
  const phone = await start(async () => ({}), "pixel", { "lihua-native": { "Apps.keepAll": keepAll } });
  await phone.setViewport(411, 1600);
  await phone.press("role:tab[Done]");
  await phone.press(proofs);
  await phone.press("text:Save All");
  await phone.waitFor("text:Saved to Downloads", patience);
  expect(kept.sort()).toEqual(files);
});

test("the files of a conversation are in one list, which looks into them, opens them and leads to their letters", async () => {
  const [looks, opened]: [[string[], number][], string[]] = [[], []];
  const look = async (...[names, first]: [string[], number]) => (looks.push([names, first]), null);
  const openPath = async (path: string) => void opened.push(path.split("/").at(-1)!);
  const native = { "lihua-native": { "Apps.look": look }, "nsh/desktop": { openPath } };
  const app = await start(async () => ({}), "macos", native);
  const [button, list] = ["label:2 Files", "text:Files in this conversation"];
  const gone = () => app.waitUntil(() => !app.shows(list));
  await app.press(row("Come to Beijing"));
  expect(app.shows("label:/^\\d+ Files?$/")).toBe(false);
  await app.press(row("Invoice 118"));
  await app.press(button);
  // The newest is first, and the letter rests meanwhile.
  await app.keyboard.press("space");
  await app.keyboard.press("e");
  await app.keyboard.press("down");
  await app.keyboard.press("enter");
  expect(looks).toEqual([[["Order WD-2291.pdf", "Invoice 118.pdf"], 0]]);
  expect([opened, placeOf("Invoice 118")]).toEqual([["Invoice 118.pdf"], "inbox"]);
  // What is chosen from a menu over the list leaves it open. A second press on its button does not.
  await app.rightClick("text:Invoice 118.pdf");
  await app.press("role:menuitem[Open]");
  await app.wait(500);
  expect([opened.length, app.shows(list)]).toEqual([2, true]);
  await app.press(button);
  await gone();
  await app.wait(500);
  await app.press(button);
  expect(app.shows("text:To Jonas Weber")).toBe(false);
  await app.press("label:Show Email, Invoice 118.pdf");
  await gone();
  expect(app.shows("text:To Jonas Weber")).toBe(true);
});

test("a name leads to all files that went either way, and these to their letters", async () => {
  const files = ["Order WD-2291.pdf", "Invoice 118.pdf", "Timetable boards, proofs.pdf", "The blue on board 4.png"];
  const jonas = "label:/jonas@weber-druck.example/ >> nth=0";
  const app = await start();
  await app.press(row("Invoice 118"));
  await app.press(jonas);
  await app.press("label:Find Their Files");
  expect(
    app
      .texts()
      .filter((text) => files.includes(text))
      .slice(-4),
  ).toEqual(files);
  await app.keyboard.press("down");
  await app.keyboard.press("down");
  await app.keyboard.press("mod+enter");
  await app.waitFor("role:header[Proofs for the timetable boards]");
  // Somebody who never sent any has none to look for.
  await app.press("role:tab[/^Inbox/]");
  await app.press(row("Would you speak in Lisbon?"));
  await app.press("label:/^Amara Okafor, amara@/ >> nth=0");
  expect([app.shows("label:Find Their Emails"), app.shows("label:Find Their Files")]).toEqual([true, false]);

  // Where the list comes up from below, so does the menu of a file, over it.
  const phone = await start(undefined, "iphone");
  await phone.press(row("Invoice 118"));
  await phone.press("label:2 Files");
  await phone.longPress("text:Invoice 118.pdf");
  await phone.press("role:menuitem[Show Email]");
  await phone.waitFor("text:To Jonas Weber");
});

test("the letter that one reads is printed, or all of its conversation", async () => {
  const printed: [page: string, title: string, place: number[]][] = [];
  const native = { "Apps.print": async (...it: (typeof printed)[number]) => void printed.push(it) };
  const app = await start(undefined, "macos", { "lihua-native": native });
  /** What it is called, and who wrote each letter in it. */
  const last = () => {
    const [page, title] = printed.at(-1)!;
    return [title, Array.from(page.matchAll(/<b><bdi>(.*?)</g), ([, name]) => name)];
  };
  await app.press(row("The winter paper is here"));
  await app.keyboard.press("mod+p");
  expect(last()).toEqual(["The winter paper is here", ["Paper &amp; Ink"]]);

  await app.press(row("Come to Beijing"));
  await app.keyboard.press("mod+p");
  await app.press("role:menuitem[Only This Email]");
  expect(last()).toEqual(["Come to Beijing", ["Tom Whitfield"]]);
  await app.waitUntil(() => !app.shows("role:menuitem"));
  await app.press("label:More actions");
  await app.press("role:menuitem[Print or Save as PDF…]");
  await app.press("role:menuitem[All 3 Emails]");
  expect(last()).toEqual(["Come to Beijing", ["Tom Whitfield", "Tom Whitfield", "Li Hua"]]);
  // On paper nobody can press a name to see the address.
  expect(printed[2][0]).toContain("To: Li Hua &lt;lihua@letters.example&gt;");
  expect(printed.length).toBe(3);
});

test("Windows prints a page in a window of its own, and Linux one that nobody sees", async () => {
  for (const system of ["windows", "linux"] as const) {
    const app = await start(undefined, system);
    const pages = () => JSON.stringify(app.layoutTree()).split('"webView"').length - 1;
    await app.press(row("Table manners (urgent)"));
    const before = pages();
    await app.keyboard.press("mod+p");
    expect(pages()).toBe(before + 1);
    expect(app.windowIds()).toEqual(system === "windows" ? ["main", "print-1"] : ["main"]);
    // The first one may still be at the printer.
    await app.press(row("Table manners (urgent)"));
    await app.keyboard.press("mod+p");
    expect(pages()).toBe(before + (system === "windows" ? 2 : 1));
    if (system === "linux") return;
    for (const id of ["print-1", "print-2"]) await app.window(id).pressClose();
    expect(app.windowIds()).toEqual(["main"]);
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
  const all = engine.threads({ view: "inbox", account: null, limit: 100 }).map(({ subject }) => subject);
  /** Those that are in full view, or are not, from the top. */
  const which = (clipped: boolean) =>
    all.filter((subject) => at(subject)?.clipped === clipped).sort((a, b) => at(a)!.y - at(b)!.y);
  const [cut] = which(true);
  const { y } = at(cut)!;
  await app.press(row(cut));
  expect([isOpen(app, cut), at(cut)!.y]).toEqual([true, y]);
  await app.keyboard.press("up");
  await app.keyboard.press("down");
  // It shows what comes next too, whichever way one goes.
  expect(which(false).findIndex((subject) => isOpen(app, subject))).toBe(which(false).length - 2);
  for (const _ of which(false)) await app.keyboard.press("down");
  const [top] = which(false);
  while (!isOpen(app, which(false)[1])) await app.keyboard.press("up");
  expect(which(false)[0]).toBe(top);
  await app.keyboard.press("up");
  expect(isOpen(app, which(false)[1])).toBe(true);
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
