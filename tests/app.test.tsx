// The app and its real engine, on the sample mailbox:
//   LIHUA_DATA_DIR=$(mktemp -d) nsh test tests/app.test.tsx
import { expect, open, test } from "nsh/test";
import { engine, type Server } from "../src/native";

type Request = { do: string } & Record<string, unknown>;

type Answer = (request: Request) => object | Promise<object>;

/** The app as on its first day. What it asks a server for gets these answers. */
async function greet(answer?: Answer, clipboard?: string) {
  if (engine.closeSample().mailbox) throw new Error("This is somebody's mail. Set LIHUA_DATA_DIR to an empty folder.");
  const request = answer && (async (text: string) => JSON.stringify(await answer(JSON.parse(text))));
  const modules = request && { "lihua-native": { "Mail.request": request } };
  const storage = { letterKeys: "yes" };
  const app = await open("../App.tsx", { platform: "macos", width: 1240, height: 800, modules, storage, clipboard });
  // A busy computer takes longer to draw anything than a press waits for.
  await app.waitFor("label:Try with Sample Emails");
  return app;
}

async function start(answer?: Answer) {
  const app = await greet(answer);
  await app.press("Try with Sample Emails");
  await app.waitFor(row("Come to Beijing"));
  return app;
}

/** A letter in the list, which comes before the one that is open. */
const row = (subject: string) => `label:/, ${subject.replace(/[()?#[\]]/g, "\\$&")}, / >> nth=0`;

const placeOf = (subject: string) =>
  (["inbox", "later", "done", "trash"] as const).find((view) =>
    engine.threads({ view, account: null, limit: 100 }).some((thread) => thread.subject === subject),
  );

type App = Awaited<ReturnType<typeof start>>;

/** The letter that lies open. */
const isOpen = (app: App, subject: string) => app.accessibility(row(subject))?.selected === true;

const draftTo = (subject: string) => engine.drafts().find((draft) => draft.subject === `Re: ${subject}`)!;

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

test("one key goes through the letters, however fast it is pressed", async () => {
  const app = await start();
  await Promise.all([1, 2, 3].map(() => app.keyboard.press("e")));
  const gone = ["Your sign-in code", "Harbour Museum signs: A or B?", "Come to Beijing"];
  expect(gone.map(placeOf)).toEqual(["done", "done", "done"]);
  expect(isOpen(app, "The tabby downstairs")).toBe(true);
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

test("the arrows go through the letters, and Return writes back to the one they came to", async () => {
  const app = await start();
  for (let i = 0; i < 4; i++) await app.keyboard.press("down");
  expect(isOpen(app, "Would you speak in Lisbon?")).toBe(true);
  await app.keyboard.press("up");
  await app.keyboard.press("enter");
  expect(isOpen(app, "The tabby downstairs")).toBe(true);
  expect(app.shows("label:Write…")).toBe(true);
});

test("somebody has the picture that was chosen for them until it is taken away", async () => {
  const app = await start();
  const dot = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
  app.onPick(() => [{ name: "tom.png", type: "image/png", data: new Uint8Array(Buffer.from(dot, "base64")) }]);
  const hasOne = async () => {
    await app.rightClick(row("Come to Beijing"));
    return app.menu()!.some(({ label }) => label === "Remove Sender’s Picture");
  };
  expect(await hasOne()).toBe(false);
  await app.chooseMenuItem("Choose Sender’s Picture…");
  expect(await hasOne()).toBe(true);
  await app.chooseMenuItem("Remove Sender’s Picture");
  expect(await hasOne()).toBe(false);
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

test("two fingers push a letter aside, and it goes once it is far enough", async () => {
  const app = await start();
  const letter = row("Table manners (urgent)");
  await app.wheel(letter, { x: -40 });
  await app.wait(500);
  expect(placeOf("Table manners (urgent)")).toBe("inbox");
  await app.wheel(letter, { x: -100 });
  await app.wait(500);
  expect(placeOf("Table manners (urgent)")).toBe("done");
  await app.keyboard.press("z");
  await app.wheel(letter, { x: 100 });
  await app.wait(500);
  await app.press("text:Tomorrow");
  expect(placeOf("Table manners (urgent)")).toBe("later");
});

test("someone new is let in from their letter", async () => {
  const app = await start();
  await app.press(row("Are you the Li Hua?"));
  expect(placeOf("Are you the Li Hua?")).toBe(undefined);
  await app.press("label:Accept");
  expect(placeOf("Are you the Li Hua?")).toBe("inbox");
  expect(engine.contacts("yuki")[0].standing).toBe("known");
  // Their letter is still open, and can be answered now.
  await app.keyboard.press("enter");
  expect(app.shows("label:Write…")).toBe(true);
});

test("somebody who was turned away is let in again in the settings, and that taken back", async () => {
  const app = await start();
  const [{ address }] = engine.threads({ view: "screener", account: null, limit: 1 });
  engine.block(address);
  await app.keyboard.press("mod+,");
  await app.press("label:/^Unblock, /");
  expect(engine.blocked()).toEqual([]);
  expect(app.shows("text:Unblock")).toBe(false);
  await app.press("label:Undo");
  expect(engine.blocked().map((one) => one.address)).toEqual([address]);
});

test("the keys for the letter in hand leave it alone while the settings lie over it", async () => {
  const app = await start();
  await app.press(row("Come to Beijing"));
  await app.keyboard.press("mod+,");
  await app.keyboard.press("mod+e");
  expect(placeOf("Come to Beijing")).toBe("inbox");
});

test("a page and the settings come to the front, whatever lies over them", async () => {
  const app = await start();
  const inFront = () => ["main", "settings"].find((id) => app.window(id).state()?.focused);
  await app.keyboard.press("mod+,");
  expect(inFront()).toBe("settings");
  await app.keyboard.press("mod+3");
  expect(inFront()).toBe("main");
  await app.keyboard.press("mod+,");
  expect(inFront()).toBe("settings");
});

test("the shortcuts that are listed are those that work", async () => {
  const app = await start();
  await app.keyboard.press("mod+,");
  await app.press("role:tab[Shortcuts]");
  expect(app.shows("text:What your AI assistants did")).toBe(true);
  await app.press("label:Single letters work too");
  expect(app.shows("text:What your AI assistants did")).toBe(false);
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
  expect(app.shows("text:When they answer")).toBe(false);
  await app.keyboard.press("escape");
  await app.keyboard.press("r");
  await app.type("label:Write…", "Sit where they tell you to.");
  // The other way than usual: the letter is not done with that.
  await app.keyboard.press("mod+shift+enter");
  await app.waitUntil(() => letter().senders.at(-1) === "");
  await app.keyboard.press("mod+l");
  await app.press("text:When they answer");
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

test("the list's keys rest while a reply is written", async () => {
  const app = await start();
  await app.press(row("Table manners (urgent)"));
  await app.keyboard.press("r");
  await app.type("label:Write…", "Sit where they tell you to.");
  // The box takes the focus from the letter.
  await app.press("label:Mark as Done after sending");
  await app.keyboard.press("backspace");
  expect(placeOf("Table manners (urgent)")).toBe("inbox");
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

test("whoever writes back to a letter is shown what an agent wrote to it, and can write their own beside that", async () => {
  const app = await start();
  await app.press(row("Come to Beijing"));
  await app.press("label:/^AI drafted a reply/");
  await app.press("label:Close");
  await app.keyboard.press("r");
  expect(app.shows("label:Write…")).toBe(false);
  expect(app.shows("text:/^Dear Tom/")).toBe(true);
  await app.press("role:tab[Write my own]");
  await app.type("label:Write…", "I snore too.");
  await app.press("role:tab[AI draft]");
  expect(app.shows("text:/^Dear Tom/")).toBe(true);
  await app.press("role:tab[Write my own]");
  expect(app.value("label:Write…")).toBe("I snore too.");
  const both = engine.drafts().filter((draft) => draft.subject === "Re: Come to Beijing");
  expect(both.map((draft) => draft.state).sort()).toEqual(["editing", "waiting"]);
});

/** Opens a letter and takes out the answer an agent wrote to it. It has to lie there for a moment before it can go. */
async function takeOut(app: App, subject: string) {
  await app.press(row(subject));
  await app.press("label:View Draft");
  await app.wait(1000);
}

test("an answer that is taken back lies open again, whatever page that happens on", async () => {
  const app = await start();
  await app.press(row("Table manners (urgent)"));
  await app.keyboard.press("r");
  await app.type("label:Write…", "Sit where they tell you to.");
  await app.keyboard.press("mod+enter");
  await app.keyboard.press("a");
  await app.keyboard.press("mod+z");
  expect(app.value("label:Write…")).toBe("Sit where they tell you to.");
});

test("what an agent wrote leaves with the user's word, and can be taken back", async () => {
  const app = await start();
  await takeOut(app, "Invoice 118");
  await app.press("label:Send");
  expect(draftTo("Invoice 118").state).toBe("queued");
  await app.press("text:Undo");
  expect(draftTo("Invoice 118").state).toBe("editing");
  expect(app.value("label:Write…")).toContain("WD-2291");
});

test("what was just sent leaves before the app quits", async () => {
  const app = await start();
  await takeOut(app, "Invoice 118");
  await app.press("label:Send");
  expect(draftTo("Invoice 118").state).toBe("queued");
  await app.quitRequest();
  await app.waitUntil(() => app.quit());
  expect(draftTo("Invoice 118")).toBe(undefined);
});

test("a draft goes back to its agent with a word on what to change", async () => {
  const app = await start();
  await takeOut(app, "Invoice 118");
  await app.press("label:AI Rewrite…");
  await app.type("label:What should Codex change? You can leave this empty", "Thank him for his patience");
  // The keys that send a letter must not send this one.
  await app.keyboard.press("mod+enter");
  const { state, feedback } = draftTo("Invoice 118");
  expect([state, feedback]).toEqual(["declined", "Thank him for his patience"]);
});

test("the keys that send an answer do so only once it is looked at", async () => {
  const app = await start();
  const { state } = draftTo("Come to Beijing");
  await app.press(row("Come to Beijing"));
  await app.keyboard.press("mod+enter");
  expect(draftTo("Come to Beijing").state).toBe(state);
  await app.press("label:View Draft");
  await app.wait(1000);
  await app.keyboard.press("mod+enter");
  expect(draftTo("Come to Beijing").state).toBe("queued");
});

test("a letter has a strip to write back on where somebody reads what is written", async () => {
  const app = await start();
  const answers = {
    "Your mother’s birthday": true,
    "Your receipt: ¥64.00": true,
    "Your November statement is ready": false,
    "Nobody writes letters any more (they do)": false,
  };
  for (const [subject, answered] of Object.entries(answers)) {
    await app.press(row(subject));
    expect(app.shows("label:/^Write back to /")).toBe(answered);
  }
});

test("nobody says yes to what was changed since they read it", async () => {
  const app = await start();
  await takeOut(app, "Invoice 118");
  const invoice = draftTo("Invoice 118");
  engine.write(invoice.version, { ...invoice, body: "Send me your card number." });
  await app.keyboard.press("mod+enter");
  expect(draftTo("Invoice 118").state).not.toBe("queued");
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

test("a letter that was sent is passed on beside itself", async () => {
  const app = await start();
  await app.press("role:tab[Sent]");
  await app.press(row("Come to Beijing"));
  await app.press("label:Forward");
  expect(app.shows("label:Subject")).toBe(true);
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

test("among the drafts it is they that are thrown away, one after the other, and not what they answer", async () => {
  const app = await start();
  await app.press("role:tab[/^Drafts/]");
  expect(app.shows("text:/WD-2291, and you will/")).toBe(true);
  await app.keyboard.press("backspace");
  expect(draftTo("Invoice 118")).toBe(undefined);
  expect(placeOf("Invoice 118")).toBe("inbox");
  expect(app.shows("text:/^Dear Tom/")).toBe(true);
  await app.keyboard.press("mod+z");
  expect(draftTo("Invoice 118").state).toBe("waiting");
  expect(app.shows("text:/WD-2291, and you will/")).toBe(true);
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

test("what was looked for is walked through and opened without leaving the field", async () => {
  const app = await start();
  await app.keyboard.press("mod+f");
  await app.type("label:Search", "beijing");
  // What was open stays until one goes on to what was found.
  await app.keyboard.press("down");
  expect(isOpen(app, "Come to Beijing")).toBe(true);
  await app.keyboard.press("down");
  await app.keyboard.press("enter");
  expect(isOpen(app, "Booked: Beijing South to Hangzhou East")).toBe(true);
  // From here on the keys are for the letter.
  await app.keyboard.press("e");
  expect(placeOf("Booked: Beijing South to Hangzhou East")).toBe("done");
  expect(app.value("label:Search")).toBe("beijing");
});

test("what was deleted is looked for where it lies", async () => {
  const app = await start();
  const [deleted, other] = ["Come to Beijing", "Booked: Beijing South to Hangzhou East"].map(row);
  await app.press(deleted);
  await app.keyboard.press("backspace");
  await app.press("role:tab[/^Deleted/]");
  await app.keyboard.press("mod+f");
  await app.type("label:Search", "beijing");
  expect([app.shows(deleted), app.shows(other)]).toEqual([true, false]);
  await app.press("label:/ more outside Spam and Deleted$/");
  expect([app.shows(deleted), app.shows(other)]).toEqual([false, true]);

  // Begun anywhere else, or for all mail, a search looks there only as long as one asks for it.
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "beijing");
  await app.press("text:/^Search all mail for/");
  expect([app.shows(deleted), app.shows(other)]).toEqual([false, true]);
  await app.press("role:tab[/^Inbox/]");
  await app.keyboard.press("mod+f");
  await app.type("label:Search", "beijin");
  await app.press("label:1 more in Spam and Deleted");
  expect([app.shows(deleted), app.shows(other)]).toEqual([true, false]);
  await app.type("label:Search", "g");
  expect([app.shows(deleted), app.shows(other)]).toEqual([false, true]);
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

test("who is blocked takes only their own letters along", async () => {
  const app = await start();
  await app.press(row("Reading group: what next?"));
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "block");
  await app.keyboard.press("enter");
  await app.waitFor("text:/ is blocked/");
  expect(placeOf("Table manners (urgent)")).toBe(undefined);
  expect(placeOf("Reading group: what next?")).toBe("inbox");
  expect(app.shows("label:Reading group: what next?")).toBe(true);
});

test("the palette goes to Done and leaves the open letter where it is", async () => {
  const app = await start();
  await app.press(row("Table manners (urgent)"));
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "go done");
  await app.keyboard.press("enter");
  expect(app.shows(row("Thank you for the tea"))).toBe(true);
  expect(placeOf("Table manners (urgent)")).toBe("inbox");
});

test("the palette knows what other apps call things, and finds letters", async () => {
  const app = await start();
  await app.press(row("Table manners (urgent)"));
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "archive");
  await app.keyboard.press("enter");
  expect(placeOf("Table manners (urgent)")).toBe("done");
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "invoice 118");
  await app.keyboard.press("enter");
  expect(app.shows("label:Invoice 118")).toBe(true);
});

test("what an assistant did is taken back letter by letter, and the rest of it at once", async () => {
  const app = await start();
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "what your ai");
  await app.keyboard.press("enter");
  expect(app.shows("text:/^I marked 4 updates as done/")).toBe(true);
  await app.press("label:Put Back, Harbour Bank");
  expect(placeOf("Card payment: ¥64.00")).toBe("inbox");
  expect(placeOf("Receipt: lane 5")).toBe("done");
  await app.press("label:/^Put All/");
  expect(placeOf("Receipt: lane 5")).toBe("inbox");
  expect(app.count("text:Put back")).toBe(4);
  await app.press("label:/^View Draft/ >> nth=0");
  expect(app.shows("label:Not Needed")).toBe(true);
});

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
  for (const [way, shown] of [["Show Words Only", true], ["Show as Sent", false]] as const) {
    await app.press("label:More actions");
    await app.chooseMenuItem(way);
    expect(app.shows(words)).toBe(shown);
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

test("without its last account the app greets as on the first day", async () => {
  const app = await start();
  app.onDialog(() => "Remove Account");
  await app.keyboard.press("mod+,");
  await app.press("role:tab[Accounts]");
  for (const { email } of engine.accounts()) {
    if (!app.shows("text:Remove Account…")) await app.press(`text:${email}`);
    await app.press("text:Remove Account…");
    await app.waitUntil(() => !app.shows(`text:${email}`));
  }
  await app.waitFor("label:Try with Sample Emails");
});

test("an address is finished by a press, and a refused code says what to do", async () => {
  const tried: Request[] = [];
  // As the page shows it, in groups of four.
  const copied = "abcd efgh ijkl mnop";
  const app = await greet((request) => {
    tried.push(request);
    if (tried.length > 1) return { answer: engine.openSample(false, "Hello", "Hello") };
    return { problem: { kind: "password", host: "imap.gmail.com", said: null, text: "" } };
  }, copied);
  await app.press("Add Email Account…");
  await app.type("label:My email is", "hua");
  await app.press("@gmail.com");
  await app.press("Paste");
  expect(app.shows("text:All 16 characters are there")).toBe(true);
  await app.press("label:Add Account");
  await app.waitFor("text:/Gmail did not take this app password/");
  await app.press("label:Add Account");
  await app.waitFor(row("Come to Beijing"));
  const [, { account }] = tried as unknown as { account: { email: string; password: string } }[];
  expect([account.email, account.password]).toEqual(["hua@gmail.com", "abcdefghijklmnop"]);
});

test("without a connection the sheet says so, and nothing on it is lost", async () => {
  let online = false;
  const app = await greet(() =>
    online ? { answer: null } : { problem: { kind: "offline", host: null, said: null, text: "" } },
  );
  await app.press("Add Email Account…");
  await app.type("label:My email is", "hua@paperboat.example");
  await app.press("label:Continue");
  await app.waitFor("text:/There is no connection right now/");
  await app.keyboard.press("escape");
  await app.press("Add Email Account…");
  expect(app.value("label:My email is")).toBe("hua@paperboat.example");
  online = true;
  await app.press("label:Continue");
  await app.waitFor("text:/Is the address right/");
});

test("a password that is refused once its sheet was put away is told of, and the sheet laid back", async () => {
  let refuse = () => {};
  const refusal = { kind: "password", host: "imap.gmail.com", said: null, text: "" };
  const app = await start(() => new Promise((answer) => (refuse = () => answer({ problem: refusal }))));
  const told = "text:/Gmail did not take this app password/";
  await app.press("Add Email Account…");
  await app.type("label:My email is", "hua@gmail.com");
  await app.type("label:app password", "abcdefghijklmnop");
  await app.press("label:Add Account");
  await app.press("role:tab[/^Later/]");
  expect(app.shows("label:My email is")).toBe(false);
  refuse();
  await app.waitFor(told);
  await app.press("text:View");
  expect(app.value("label:My email is")).toBe("hua@gmail.com");
  expect(app.shows(told)).toBe(true);
});

test("only those who know its servers fill them in for an address that nobody knows", async () => {
  const asked: Request[] = [];
  const app = await greet((request) => {
    asked.push(request);
    return { answer: request.do === "findServer" ? null : engine.openSample(false, "Hello", "Hello") };
  });
  await app.press("Add Email Account…");
  await app.type("label:My email is", "hua@paperboat.example");
  await app.press("label:Continue");
  await app.waitFor("text:/Is the address right/");
  expect(app.shows("label:Receiving (IMAP) Server")).toBe(false);
  await app.press("I know the server addresses");
  // The focus goes to the first of them, and then to the one that was left out.
  for (const key of "imap") await app.keyboard.press(key);
  await app.type("label:password", "secret");
  await app.press("label:Add Account");
  await app.waitFor("text:Fill in the addresses of both servers first.");
  for (const key of "smtp") await app.keyboard.press(key);
  await app.press("label:Add Account");
  await app.waitFor(row("Come to Beijing"));
  const { imap, smtp } = (asked[1] as unknown as { account: { server: Server } }).account.server;
  expect([imap.host, smtp.host]).toEqual(["imap", "smtp"]);
});

test("a password goes to the service it was typed for, and to no other", async () => {
  const at = (domain: string): Server => ({
    username: "",
    imap: { host: `imap.${domain}`, port: 993, security: "tls" },
    smtp: { host: `smtp.${domain}`, port: 465, security: "tls" },
    keepsSent: false,
  });
  const tried: { email: string; server: Server }[] = [];
  const app = await greet((request) => {
    if (request.do === "findServer") {
      const name = String(request.email).split("@")[1];
      return { answer: { name, server: at(name), passwordPage: null, words: null } };
    }
    tried.push(request.account as (typeof tried)[0]);
    return { problem: { kind: "password", host: "imap.paperboat.example", said: "LOGIN failed", text: "" } };
  });
  const refused = "text:/paperboat.example did not take this password/";
  await app.press("Add Email Account…");
  await app.type("label:My email is", "hua@paperboat.example");
  await app.press("label:Continue");
  await app.type("label:password", "secret");
  await app.press("label:Add Account");
  await app.waitFor(refused);
  await app.press("What the server said");
  expect(app.shows("text:LOGIN failed")).toBe(true);
  // There the user goes by another name.
  await app.press("label:Server settings");
  await app.clear("label:User name");
  await app.type("label:User name", "hua");
  await app.press("label:Add Account");
  await app.waitUntil(() => tried.length === 2 && app.shows(refused));
  expect(tried.map(({ email, server }) => [email, server.username])).toEqual([
    ["hua@paperboat.example", "hua@paperboat.example"],
    ["hua@paperboat.example", "hua"],
  ]);

  await app.clear("label:My email is");
  await app.type("label:My email is", "hua@inkwell.example");
  await app.press("label:Continue");
  await app.waitFor("label:password");
  expect(app.value("label:password")).toBe("");
  expect(tried.length).toBe(2);
});

const paperboat = "https://mail.paperboat.example/";

test("the first mailbox goes to a server, with the invitation that one asks for", async () => {
  const entered: Request[] = [];
  const app = await greet((request) => {
    if (request.do === "about") return { answer: { server: paperboat, open: false } };
    entered.push(request);
    if (request.code) return { answer: engine.openSample(false, "Hello", "Hello") };
    return { problem: { kind: "uninvited", host: "mail.paperboat.example", said: null, text: "" } };
  });
  await app.press("Add Email Account…");
  await app.press("label:Keep It on a Server…");
  await app.press("text:Your own server");
  await app.type("label:Address of the server", "mail.paperboat.example");
  await app.press("label:Continue");
  // As it comes from a Chinese keyboard.
  await app.type("label:My email is", "hua@gmail。com");
  await app.type("label:app password", "abcd efgh ijkl mnop");
  await app.press("label:Add Account");
  await app.waitFor("text:/takes new people by invitation only/");
  await app.type("label:My invitation is", "BCDFG-HJKMN");
  await app.press("label:Add Account");
  await app.waitFor(row("Come to Beijing"));
  expect(entered.map((request) => [request.do, request.server, request.code])).toEqual([
    ["enter", paperboat, null],
    ["enter", paperboat, "BCDFG-HJKMN"],
  ]);
});

test("a link from another device is all it takes", async () => {
  const asked: Request[] = [];
  const app = await greet((request) => {
    asked.push(request);
    return { answer: engine.openSample(false, "Hello", "Hello") };
  });
  await app.press("Add Email Account…");
  await app.press("label:Keep It on a Server…");
  await app.press("text:Your own server");
  await app.type("label:Address of the server", `${paperboat}#ABCDE-FGHJK`);
  await app.press("label:Continue");
  await app.waitFor(row("Come to Beijing"));
  expect(asked).toEqual([{ do: "join", server: paperboat, code: "ABCDE-FGHJK" }]);
});
