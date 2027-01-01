// Going through the letters, and dealing with them.
import { expect, test } from "nsh/test";
import { engine } from "../src/native";
import { isOpen, patience, placeOf, row, start } from "./start";

test("every page is a press away, and has a letter open", async () => {
  const app = await start();
  const pages = {
    Later: "Your lease, flat 302",
    Done: "Thank you for the tea",
    Sent: "Come to Beijing",
    Inbox: "Your sign-in code",
  };
  for (const [tab, subject] of Object.entries(pages)) {
    await app.press(`role:tab[/^${tab}/]`);
    expect(app.shows(row(subject))).toBe(true);
    expect(app.count("label:More actions")).toBe(1);
  }
  expect(isOpen(app, "Your sign-in code")).toBe(true);
});

test("a letter that is dealt with gives way to the next, and is open again once taken back", async () => {
  const app = await start();
  await app.press(row("Come to Beijing"));
  await app.keyboard.press("mod+e");
  expect(placeOf("Come to Beijing")).toBe("done");
  expect(isOpen(app, "The tabby downstairs")).toBe(true);
  await app.keyboard.press("mod+z");
  expect(placeOf("Come to Beijing")).toBe("inbox");
  expect(isOpen(app, "Come to Beijing")).toBe(true);
});

test("a sign-in code is copied in the list, and its letter put away there like any other", async () => {
  const app = await start();
  const letter = row("Your sign-in code");
  await app.hover(letter);
  await app.press(`${letter} >> label:/^Copy code 482 913/`);
  expect(app.clipboard()).toBe("482913");
  // The large button over the letter says so in its place, and then what it does again.
  await app.press("text:Copy 482 913");
  expect(app.shows("text:Copied")).toBe(true);
  await app.wait(2100);
  expect(app.shows("text:Copied")).toBe(false);
  await app.press(`${letter} >> label:Done`);
  expect(placeOf("Your sign-in code")).toBe("done");
});

test("a letter that comes up by itself is not read before the user turns to it", async () => {
  const app = await start();
  const thread = (subject: string) =>
    engine.threads({ view: "inbox", account: null, limit: 100 }).find((thread) => thread.subject === subject)!;
  await app.wait(3000);
  expect(thread("Your sign-in code").unread).toBe(true);
  await app.press(row("The tabby downstairs"));
  await app.waitUntil(() => !thread("The tabby downstairs").unread);
  // The next one comes up as this one goes, with its account.
  await engine.removeAccount(thread("The tabby downstairs").accountId);
  await app.waitUntil(() => isOpen(app, "Would you speak in Lisbon?"));
  await app.wait(3000);
  expect(thread("Would you speak in Lisbon?").unread).toBe(true);
});

test("the letters that look out from under the open one are taken up by a press", async () => {
  const app = await start();
  await app.press(row("Come to Beijing"));
  // All that is seen of it is its edge at the right.
  const edge = { x: app.layout("label:Next: Amara Okafor")!.width - 4, y: 200 };
  await app.press("label:Next: Amara Okafor", { position: edge });
  expect(isOpen(app, "Would you speak in Lisbon?")).toBe(true);
});

test("several letters are filed in one go, and taken back in one", async () => {
  const app = await start();
  await app.press(row("Come to Beijing"));
  for (let i = 0; i < 2; i++) await app.keyboard.press("shift+j");
  await app.keyboard.press("e");
  const done = () => engine.threads({ view: "done", account: null, limit: 100 }).length;
  const filed = done();
  await app.waitFor("text:3 done");
  await app.keyboard.press("z");
  expect(done()).toBe(filed - 3);
});

test("what is pinned stands before the others, and under its own name", async () => {
  const app = await start();
  const inbox = () => app.texts().join("\n");
  await app.press(row("Table manners (urgent)"));
  await app.press("label:Pin");
  expect(inbox()).toMatch(/Pinned[^]*Mei Lin[^]*Table manners[^]*People\n6/);
  await app.keyboard.press("p");
  expect(inbox()).toMatch(/Pinned[^]*Mei Lin[^]*People\n7[^]*Table manners/);
});

test("what is pinned stays in reach once it is dealt with", async () => {
  const app = await start();
  await app.press(row("Table manners (urgent)"));
  await app.keyboard.press("p");
  await app.keyboard.press("e");
  await app.press("role:tab[Pins]");
  expect(app.shows(row("Table manners (urgent)"))).toBe(true);
});

test("somebody new who is pinned waits where they were, and hides nobody else", async () => {
  const app = await start();
  const strangers = engine.threads({ view: "screener", account: null, limit: 100 });
  engine.act({ to: "pin" }, [strangers[1]]);
  await app.press(`label:New senders ${strangers.length}`);
  for (const { subject } of strangers) expect(app.shows(row(subject))).toBe(true);
});

test("all letters are picked, those too that were folded away, and let go of again", async () => {
  const app = await start();
  const all = (["inbox", "screener"] as const).flatMap((view) => engine.threads({ view, account: null, limit: 100 }));
  await app.keyboard.press("mod+a");
  expect(app.shows(`text:${all.length} selected`)).toBe(true);
  await app.keyboard.press("escape");
  expect(app.shows("text:/ selected$/")).toBe(false);
});

test("what machines sent is done in one go, and nothing else with it", async () => {
  const app = await start();
  const inbox = () => engine.counts(null);
  const { people, notices, newsletters } = inbox();
  await app.press("label:Updates 6");
  await app.press("label:/^Updates, Mark 6 done/");
  // The code that somebody may be waiting for is none of the six.
  expect(inbox()).toMatchObject({ people, notices: notices - 6, newsletters });
  await app.press("label:Undo");
  expect(inbox()).toMatchObject({ people, notices, newsletters });
});

test("what was deleted goes for good once the user has said so again, and is not to be had back", async () => {
  const app = await start();
  const letters = ["Come to Beijing", "The tabby downstairs"];
  await app.press(row(letters[0]));
  for (const _ of letters) await app.keyboard.press("backspace");
  await app.press("role:tab[Deleted]");
  expect(letters.map((subject) => app.shows(row(subject)))).toEqual([true, true]);

  const asked: string[] = [];
  let answer = "Cancel";
  let meanwhile = () => {};
  app.onDialog(({ title, message }) => {
    asked.push(`${title} ${message}`);
    meanwhile();
    return answer;
  });
  await app.press("label:Empty…");
  await app.waitUntil(() => asked.length === 1);
  expect(letters.map(placeOf)).toEqual(["trash", "trash"]);

  // Another one comes there while they are asked, and stays.
  const late = engine.threads({ view: "inbox", account: null, limit: 1 })[0];
  meanwhile = () => void engine.act({ to: "trash" }, [late]);
  answer = "Delete for Good";
  await app.press("label:Empty…");
  await app.waitUntil(() => letters.every((subject) => !placeOf(subject)));
  expect(asked[1]).toContain("deleted from Personal, Work, and Side project for good");
  expect(placeOf(late.subject)).toBe("trash");

  meanwhile = () => {};
  await app.press("label:Empty…");
  await app.waitFor("text:Nothing deleted");
  expect(app.shows("label:Empty…")).toBe(false);
  await app.keyboard.press("mod+z");
  expect(letters.map(placeOf)).toEqual([undefined, undefined]);
  await app.press("role:tab[/^Inbox/]");
  expect(app.shows(row("Table manners (urgent)"))).toBe(true);
});

test("a letter that was put off comes back early when it is asked to", async () => {
  const app = await start();
  await app.keyboard.press("2");
  await app.press(row("Your lease, flat 302"));
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "move to inbox");
  await app.keyboard.press("enter");
  expect(placeOf("Your lease, flat 302")).toBe("inbox");
});

test("a letter waits for its answer once it was written back to", async () => {
  const app = await start();
  engine.setSettings({ undoSendSeconds: 0 });
  const letter = () =>
    (["inbox", "later"] as const)
      .flatMap((view) => engine.threads({ view, account: null, limit: 100 }))
      .find(({ subject }) => subject === "Table manners (urgent)")!;
  await app.press(row("Table manners (urgent)"));
  await app.keyboard.press("mod+l");
  expect(app.shows("text:Tomorrow")).toBe(true);
  expect(app.shows("text:Not at all")).toBe(false);
  await app.keyboard.press("escape");
  await app.keyboard.press("r");
  await app.type("label:Write…", "Sit where they tell you to.");
  // The other way than usual: the letter is not done with that.
  await app.keyboard.press("mod+shift+enter");
  await app.waitUntil(() => !app.shows("text:Sending…"), patience);
  await app.keyboard.press("mod+l");
  await app.press("text:Not at all");
  expect([letter().place, letter().laterUntil]).toEqual(["later", null]);
});

test("a time can be written, and nothing happens to a letter as long as it cannot be read", async () => {
  const app = await start();
  await app.press(row("Come to Beijing"));
  await app.keyboard.press("mod+l");
  await app.type("label:Type a time", "some day");
  await app.keyboard.press("enter");
  expect(app.shows("text:Cannot read this as a time")).toBe(true);
  expect(placeOf("Come to Beijing")).toBe("inbox");
  await app.clear("label:Type a time");
  await app.type("label:Type a time", "in 3 days");
  await app.keyboard.press("enter");
  expect(placeOf("Come to Beijing")).toBe("later");
});
