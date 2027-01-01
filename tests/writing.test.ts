// Answering, and writing to somebody.
import { expect, test } from "nsh/test";
import { engine } from "../src/native";
import { draftTo, isOpen, patience, placeOf, row, start, statement, unfold } from "./start";

test("a letter has a strip to write back on where somebody reads what is written", async () => {
  const app = await start();
  const answers = {
    "Your mother’s birthday": true,
    "Your receipt: ¥64.00": true,
    [statement()]: false,
    // From an address that takes answers, which it wants at one that does not.
    "Booked: Beijing South to Hangzhou East": false,
    "Nobody writes letters any more (they do)": false,
  };
  await unfold(app);
  for (const [subject, answered] of Object.entries(answers)) {
    await app.press(row(subject));
    expect(app.shows("label:/^Write back to /")).toBe(answered);
  }
  const ticket = "Booked: Beijing South to Hangzhou East";
  await app.press(row(ticket));
  await app.press(`label:${ticket} >> label:/Everybody on this email/`);
  expect(app.shows("label:noreply@railtickets.example")).toBe(true);
});

test("a reply stays with its conversation", async () => {
  const app = await start();
  await app.press(row("Table manners (urgent)"));
  await app.keyboard.press("r");
  await app.type("label:Write…", "Sit where they tell you to.");
  await app.press(row("Would you speak in Lisbon?"));
  expect(app.shows("label:Write…")).toBe(false);
  await app.press(row("Table manners (urgent)"));
  expect(app.value("label:Write…")).toBe("Sit where they tell you to.");
});

test("a reply is put away under its letter, and goes on from there", async () => {
  const app = await start();
  await app.press(row("Table manners (urgent)"));
  await app.keyboard.press("r");
  await app.type("label:Write…", "Sit where they tell you to.");
  await app.press("label:Close");
  expect(app.shows("label:Write…")).toBe(false);
  await app.press("label:Continue");
  expect(app.value("label:Write…")).toBe("Sit where they tell you to.");
  // Nothing is kept of one that says nothing.
  await app.clear("label:Write…");
  await app.press("label:Close");
  expect(app.shows("label:Continue")).toBe(false);
  expect(draftTo("Table manners (urgent)")).toBe(undefined);
});

test("a conversation is opened at its newest letter, also where the user wrote that", async () => {
  const app = await start();
  engine.setSettings({ undoSendSeconds: 0 });
  const [letter, words] = ["Table manners (urgent)", "Sit where they tell you to."];
  await app.press(row(letter));
  await app.keyboard.press("r");
  await app.type("label:Write…", words);
  // The other way than usual: the letter is not done with that.
  await app.keyboard.press("mod+shift+enter");
  await app.waitUntil(() => draftTo(letter) === undefined, patience);
  await app.press(row("Come to Beijing"));
  await app.press(row(letter));
  const [list, page] = app.texts().join("\n").split("To Leslie Grant");
  expect(list).toContain(`${letter}\nMe: ${words}`);
  expect(page).toMatch(new RegExp(`^\\n${letter.replace(/[()]/g, "\\$&")}[^]*${words}[^]*Leslie Grant\\nLi Hua, help`));
  expect(app.shows("label:/^Write back to Leslie Grant/")).toBe(true);
});

test("a conversation that turned to something else is called that, and an older letter what it was", async () => {
  const app = await start();
  engine.setSettings({ undoSendSeconds: 0 });
  const [letter, own] = ["Table manners (urgent)", "Where to sit"];
  const { id } = engine.threads({ view: "inbox", account: null, limit: 100 }).find((one) => one.subject === letter)!;
  const answer = engine.reply(engine.thread(id).messages[0].id, false);
  engine.send(engine.write(null, { ...answer, subject: own, body: "Where they tell you to." }), Date.now());
  await app.waitFor(row(own), patience);
  await app.press(row(own));
  expect(app.shows(`role:header[${own}]`)).toBe(true);
  expect(app.shows("label:/^Leslie Grant, .*, Table manners .*, Li Hua, help/")).toBe(true);
});

test("an answer that was begun goes to everybody once that is asked for", async () => {
  const app = await start();
  await app.press(row("Reading group: what next?"));
  await app.keyboard.press("r");
  await app.type("label:Write…", "Something short.");
  expect(app.shows("label:To Leslie Grant")).toBe(true);
  await app.keyboard.press("escape");
  await app.keyboard.press("shift+r");
  expect(app.shows("label:To Leslie Grant, Tom Whitfield, Peter Novak")).toBe(true);
  expect(app.value("label:Write…")).toBe("Something short.");
});

test("a reply settles its conversation, and both are taken back at once", async () => {
  const app = await start();
  await app.press(row("Table manners (urgent)"));
  await app.keyboard.press("r");
  await app.type("label:Write…", "Sit where they tell you to.");
  await app.keyboard.press("mod+enter");
  expect(placeOf("Table manners (urgent)")).toBe("done");
  expect(app.shows("label:Write…")).toBe(false);
  await app.press("text:Undo");
  expect(placeOf("Table manners (urgent)")).toBe("inbox");
  expect(app.value("label:Write…")).toBe("Sit where they tell you to.");
});

test("the user is reminded of an answer that nobody has written back to", async () => {
  const app = await start();
  const letter = "Table manners (urgent)";
  await app.press(row(letter));
  await app.keyboard.press("r");
  await app.type("label:Write…", "Sit where they tell you to.");
  await app.press("label:Remind Me If No One Answers");
  await app.press("text:Tomorrow");
  // It waits for that then, and is not done with.
  expect(app.shows("label:/^If no answer, back tomorrow /")).toBe(true);
  expect(app.shows("label:Mark as Done after sending")).toBe(false);
  await app.keyboard.press("mod+enter");
  expect(placeOf(letter)).toBe("later");
  await app.press("text:Undo");
  expect(placeOf(letter)).toBe("inbox");
  expect(app.shows("label:/^If no answer, back tomorrow /")).toBe(true);
});

test("a letter that went out before can be waited for, and says so once it is back", async () => {
  const app = await start();
  engine.setSettings({ undoSendSeconds: 0 });
  const letter = "Table manners (urgent)";
  await app.press(row(letter));
  await app.keyboard.press("r");
  await app.type("label:Write…", "Sit where they tell you to.");
  await app.keyboard.press("mod+enter");
  await app.waitUntil(() => draftTo(letter) === undefined, patience);
  await app.press("role:tab[Sent]");
  await app.press(row(letter));
  await app.press("label:Remind Me If No One Answers >> nth=0");
  // Without a time nothing would change: it is out of the way, and an answer brings it back.
  expect(app.shows("text:Tomorrow")).toBe(true);
  expect(app.shows("text:Not at all")).toBe(false);
  await app.press("text:Tomorrow");
  // It is in Sent all the same, so nothing else opens.
  expect(placeOf(letter)).toBe("later");
  expect(isOpen(app, letter)).toBe(true);
  expect(app.shows("text:/^If no answer, back tomorrow/ >> nth=1")).toBe(true);
  await app.keyboard.press("mod+z");
  expect(placeOf(letter)).toBe("done");
  expect(isOpen(app, letter)).toBe(true);
  const [thread] = engine.threads({ view: "sent", account: null, limit: 1 });
  engine.act({ to: "later", until: Date.now() + 500 }, [thread]);
  await app.keyboard.press("1");
  await app.waitFor("text:No answer yet", patience);
});

test("an answer that is taken back lies open again, whatever page that happens on", async () => {
  const app = await start();
  await app.press(row("Table manners (urgent)"));
  await app.keyboard.press("r");
  await app.type("label:Write…", "Sit where they tell you to");
  await app.keyboard.press("mod+enter");
  await app.keyboard.press("a");
  await app.keyboard.press("mod+z");
  // The caret is back in it too.
  await app.wait(500);
  await app.keyboard.press(".");
  expect(app.value("label:Write…")).toBe("Sit where they tell you to.");
});

test("any letter of a conversation is answered by itself", async () => {
  const app = await start();
  await app.press(row("Reading group: what next?"));
  await app.press("label:/^Peter Novak, .*Something short, please/");
  await app.press("label:Reply, Peter Novak");
  expect(app.shows("label:To Peter Novak")).toBe(true);
});

test("a letter that was sent is passed on beside itself", async () => {
  const app = await start();
  await app.press("role:tab[Sent]");
  await app.press(row("Come to Beijing"));
  await app.press("label:Forward");
  expect(app.shows("label:Subject")).toBe(true);
});

test("who a letter goes to is typed, and nothing typed is passed over", async () => {
  const app = await start();
  const type = async (text: string) => {
    for (const key of text) await app.keyboard.press(key);
  };
  const letter = () => engine.drafts().find((draft) => draft.subject.startsWith("tea"));
  await app.keyboard.press("mod+n");
  await type("tom");
  // Takes the first name offered, and goes on to the next field.
  await app.keyboard.press("tab");
  await type("tea");
  await app.keyboard.press("tab");
  await type("now");
  await app.type("label:To", "nobody");
  // Nothing is sent that has only just come up.
  await app.wait(1000);
  await app.keyboard.press("mod+enter");
  await app.waitFor("text:“nobody” is not a whole email address");
  expect(letter()?.state).not.toBe("queued");
  // A whole name is enough once the field is left, and so is an address.
  await app.clear("label:To");
  await app.type("label:To", "Jonas Weber");
  await app.type("label:Subject", "!");
  await app.type("label:To", "mei@paperboat.example");
  await app.keyboard.press("mod+enter");
  expect(letter()?.state).toBe("queued");
  expect(letter()?.to.map(({ name }) => name)).toEqual(["Tom Whitfield", "Jonas Weber", ""]);
});

test("Return takes a person, stays at a name that nobody goes by, and goes on once nothing is typed", async () => {
  const app = await start();
  const press = async (...keys: string[]) => {
    for (const key of keys) await app.keyboard.press(key);
  };
  await press("mod+n", ..."tom", "enter", ..."xy", "enter");
  expect(app.value("label:To")).toBe("xy");
  await press("backspace", "backspace", "enter", ..."tea");
  expect(app.value("label:Subject")).toBe("tea");
  // Backspace after them takes the last one back.
  await app.type("label:To", "jonas");
  await press("enter", "backspace");
  // The keyboard on a phone's glass has no keys, only this.
  await app.type("label:To", "mei l");
  await app.submit("label:To");
  await app.wait(1000);
  const letter = engine.drafts().find((draft) => draft.subject === "tea");
  expect(letter?.to.map(({ name }) => name)).toEqual(["Tom Whitfield", "Mei Lin"]);
});

test("a mail address that is pressed in another app begins a letter of its own", async () => {
  const app = await start();
  await app.press(row("Come to Beijing"));
  await app.openWithUrl("mailto:mei@paperboat.example?subject=Paper%20%26%20ink&body=Two+one%0AThanks!");
  await app.wait(1000);
  await app.keyboard.press("mod+enter");
  const letter = engine.drafts().find((draft) => draft.subject === "Paper & ink");
  expect([letter?.state, letter?.threadId, letter?.to[0].address]).toEqual(["queued", null, "mei@paperboat.example"]);
  expect(letter?.body).toBe("Two+one  \nThanks!");
});

test("a letter goes out from another address of its account", async () => {
  const app = await start();
  await app.keyboard.press("mod+,");
  await app.press("role:tab[Accounts]");
  await app.press(`text:${engine.accounts()[0].email}`);
  await app.type("label:Other addresses", "hua@boats.example");
  await app.keyboard.press("mod+n");
  await app.press("label:Address it is sent from");
  await app.press("text:/hua@boats.example/");
  await app.type("label:Subject", "boats");
  await app.type("label:To", "mei@paperboat.example");
  await app.type("label:Write…", "Yes.");
  await app.keyboard.press("mod+enter");
  expect(engine.drafts().find((draft) => draft.subject === "boats")?.from).toBe("hua@boats.example");
});

test("a letter that leaves later still does after somebody looked at it again", async () => {
  const app = await start();
  const planned = () => engine.drafts().find((draft) => draft.subject === "Birthday")!;
  await app.keyboard.press("mod+n");
  await app.type("label:To", "mei@paperboat.example,");
  await app.type("label:Subject", "Birthday");
  await app.type("label:Write…", "The candle is 10 * 20 * 30 mm.");
  await app.press("label:Send Later");
  await app.press("text:Tomorrow");
  const { sendAt } = planned();
  await app.press("role:tab[/^Drafts/]");
  await app.press("label:/Birthday/ >> nth=0");
  await app.press("label:Edit");
  expect(planned().state).toBe("editing");
  await app.keyboard.press("escape");
  expect(planned().state).toBe("queued");
  expect(planned().sendAt).toBe(sendAt);
  expect(engine.opening(planned())).toBe("The candle is 10 * 20 * 30 mm.");
});

const sample = (name: string) => new URL(`../crates/lihua-core/sample/${name}`, import.meta.url).href;

// The headless runner has no picture to show, which is also what comes of one that is lost.
test("a picture that goes along is looked at, and put away again whether it is there or not", async () => {
  const app = await start();
  await app.keyboard.press("mod+n");
  await app.type("label:To", "mei@paperboat.example,");
  await app.type("label:Subject", "The cat");
  await app.dropFiles("label:Attach Files…", [sample("cat.png")]);
  await app.waitFor("text:cat.png");
  await app.press("label:Send Later");
  await app.press("text:Tomorrow");
  await app.press("role:tab[/^Drafts/]");
  await app.press("label:/The cat/ >> nth=0");
  await app.press("label:/^cat.png/");
  await app.waitFor("text:This picture cannot be had right now.");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("role:dialog[Picture]"));
});

test("a picture stands in the text where it was let go, and whatever else came with it goes along beside that", async () => {
  const app = await start();
  const words = "就是它：又走了。";
  /** What its draft says, with the picture by its name, and the files of that. */
  const keeps = (...what: string[]) =>
    app.waitUntil(() => {
      const { body, files } = engine.drafts().find((draft) => draft.subject === "The cat")!;
      const text = files.reduce((text, { id, name }) => text.replace(id, name), body);
      return [text, ...files.map(({ name }) => name)].join("\n") === what.join("\n");
    }, patience);
  await app.keyboard.press("mod+n");
  await app.type("label:Subject", "The cat");
  await app.type("label:Write…", words);
  for (const _ of "又走了。") await app.keyboard.press("left");
  await app.dropFiles("label:Write…", [sample("cat.png"), sample("cat.svg")]);
  await app.waitFor("label:cat.png");
  expect(app.shows("text:cat.svg")).toBe(true);
  expect(app.shows("text:cat.png")).toBe(false);
  const all = ["就是它：\n\n![cat.png](cat.png?width=560)\n\n又走了。", "cat.svg", "cat.png"];
  await keeps(...all);
  await app.keyboard.press("mod+z");
  await keeps(words, "cat.svg");
  await app.keyboard.press("mod+shift+z");
  await keeps(...all);

  // A press on it is for what can be done with it.
  const width = () => app.layout("label:cat.png")!.width;
  await app.press("label:cat.png");
  await app.press("label:Medium");
  expect(width()).toBe(373);
  await app.drag("label:Width", { x: -73, y: 0 });
  expect(width()).toBe(300);
  // The keys are still for the letter.
  await app.keyboard.press("mod+z");
  expect(width()).toBe(373);
  await app.press("label:Attach Instead");
  await keeps("就是它：\n\n又走了。", "cat.svg", "cat.png");
  expect(app.shows("label:cat.png")).toBe(false);
  await app.press("label:Put cat.png into the text");
  await app.press("label:cat.png");
  await app.press("label:Attach Instead");
  await keeps("就是它：\n\n又走了。", "cat.svg", "cat.png");
  await app.press("label:Put cat.png into the text");
  await app.press("label:cat.png");
  await app.press("label:Remove Picture");
  await keeps("就是它：\n\n又走了。", "cat.svg");
});

/** Writes a letter as another mail program would. */
function writeElsewhere(subject: string, body: string) {
  const [{ id: accountId, email: from }] = engine.accounts();
  const nobody = { to: [], cc: [], bcc: [] };
  return engine.write(null, {
    accountId,
    from,
    ...nobody,
    kind: "new",
    messageId: null,
    subject,
    body,
    files: [],
    answer: null,
    remindAt: null,
  });
}

test("a letter that lies open follows its draft, which may be changed or sent in another mail program", async () => {
  const app = await start();
  const boats = () => engine.drafts().filter(({ subject }) => subject === "Boats");
  const change = (body: string) => engine.write(boats()[0].version, { ...boats()[0], body });
  const says = (words: string) => app.waitUntil(() => app.value("label:Write…") === words);
  writeElsewhere("Boats", "Shall we row?");
  await app.press("role:tab[/^Drafts/]");
  await app.press("label:/Boats/ >> nth=0");
  await app.press("label:Continue");
  await says("Shall we row?");
  expect(app.accessibility("label:/Boats/ >> nth=0")?.selected).toBe(true);
  change("Shall we sail?");
  await says("Shall we sail?");
  // What is written on it here at the same time is a draft of its own.
  change("Shall we stay?");
  await app.type("label:Write…", " Or swim?");
  await app.waitUntil(() => boats().length === 2);
  expect(app.value("label:Write…")).toBe("Shall we sail? Or swim?");
  expect(boats().map(({ body }) => body)).toContain("Shall we stay?");
  engine.discard(boats().find(({ body }) => body.endsWith("swim?"))!);
  await app.waitFor("text:This draft was sent or deleted somewhere else");
  expect(app.shows("label:Write…")).toBe(false);
});

test("a draft that is only looked at stays as it is, also an answer that says nothing yet", async () => {
  const app = await start();
  const inbox = engine.threads({ view: "inbox", account: null, limit: 100 });
  const { id, subject } = inbox.find((thread) => thread.subject === "Table manners (urgent)")!;
  const { version } = engine.write(null, engine.reply(engine.thread(id).messages[0].id, false));
  await app.press("role:tab[/^Drafts/]");
  await app.press("label:/Table manners/ >> nth=0");
  await app.press("label:Continue");
  await app.waitFor("label:Write…");
  await app.press("label:Close");
  expect(draftTo(subject).version).toBe(version);
});

test("a letter that is signed already is not signed again", async () => {
  const app = await start();
  engine.updateAccount(engine.accounts()[0].id, { signature: "Yours by pigeon" });
  writeElsewhere("Boats", "Shall we row?");
  writeElsewhere("Kites", "Shall we fly?\n\n--\n\nYour friend");
  await app.press("role:tab[/^Drafts/]");
  const signed = (times: number) =>
    app.waitUntil(() => app.texts().filter((text) => text === "Yours by pigeon").length === times);
  await app.press("label:/Boats/ >> nth=0");
  await signed(1);
  await app.press("label:/Kites/ >> nth=0");
  await signed(0);
});

test("a press on the signature is for the letter that it stands under", async () => {
  const app = await start();
  engine.updateAccount(engine.accounts()[0].id, { signature: "Yours by pigeon" });
  await app.keyboard.press("mod+n");
  await app.waitFor("text:Yours by pigeon", patience);
  // The keys are for whom it goes to until then.
  await app.press("text:Yours by pigeon");
  await app.keyboard.press("w");
  expect(app.value("label:Write…")).toBe("w");
});

test("a draft lies there to be read, and takes the keys only once somebody writes on it", async () => {
  const app = await start();
  writeElsewhere("Boats", "Shall we ro");
  writeElsewhere("Kites", "");
  const isLit = (subject: string) => app.accessibility(`label:/${subject}/ >> nth=0`)?.selected === true;
  await app.press("role:tab[/^Drafts/]");
  for (const subject of ["Kites", "Boats"]) {
    await app.press(`label:/${subject}/ >> nth=0`);
    expect([isLit(subject), app.shows("label:Write…")]).toEqual([true, false]);
  }
  // The keys go on through the list.
  await app.keyboard.press("up");
  expect(isLit("Boats")).toBe(false);
  await app.press("label:/Boats/ >> nth=0");
  // The list says how it begins as well.
  await app.press("text:Shall we ro >> nth=1");
  await app.waitFor("label:Write…");
  await app.keyboard.press("w");
  expect(app.value("label:Write…")).toBe("Shall we row");
  await app.keyboard.press("escape");
  // And Return goes on with it too.
  await app.keyboard.press("enter");
  await app.waitFor("label:Write…");
  expect(app.value("label:Write…")).toBe("Shall we row");
});
