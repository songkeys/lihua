// What agents wrote and did, and who has the last word on it.
import { expect, test } from "nsh/test";
import { engine } from "../src/native";
import { type App, draftTo, isOpen, patience, placeOf, row, start } from "./start";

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
  // Among the drafts it is the one that was pressed that lies there and is thrown away.
  await app.keyboard.press("escape");
  await app.press("role:tab[/^Drafts/]");
  await app.press("text:/I snore too/");
  expect([app.shows("label:Write…"), app.shows("text:/^Dear Tom/")]).toEqual([false, false]);
  await app.keyboard.press("backspace");
  expect([app.shows("text:/I snore too/"), app.count("text:/^Re: Come to Beijing/")]).toEqual([false, 1]);
});

/** Opens a letter and takes out the answer an agent wrote to it. It has to lie there for a moment before it can go. */
async function takeOut(app: App, subject: string) {
  await app.press(row(subject));
  await app.press("label:View Draft");
  await app.wait(1000);
}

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

test("the keys that send an answer rest while something lies over it", async () => {
  const app = await start();
  await takeOut(app, "Invoice 118");
  await app.press("label:2 Files");
  await app.keyboard.press("mod+shift+enter");
  expect(draftTo("Invoice 118").state).toBe("waiting");
  await app.keyboard.press("escape");
  await app.keyboard.press("mod+shift+enter");
  expect(draftTo("Invoice 118").state).toBe("queued");
});

test("nobody says yes to what was changed since they read it", async () => {
  const app = await start();
  await takeOut(app, "Invoice 118");
  const invoice = draftTo("Invoice 118");
  engine.write(invoice.version, { ...invoice, body: "Send me your card number." });
  await app.keyboard.press("mod+enter");
  expect(draftTo("Invoice 118").state).not.toBe("queued");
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

test("among the drafts it is they that are thrown away, one after the other, and not what they answer", async () => {
  const app = await start();
  await app.press("role:tab[/^Drafts/]");
  await app.press("label:/Invoice 118/ >> nth=0");
  await app.keyboard.press("backspace");
  expect(draftTo("Invoice 118")).toBe(undefined);
  expect(placeOf("Invoice 118")).toBe("inbox");
  expect(app.shows("text:/^Dear Tom/")).toBe(true);
  await app.keyboard.press("mod+z");
  expect(draftTo("Invoice 118").state).toBe("waiting");
  expect(app.shows("text:/WD-2291, and you will/")).toBe(true);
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

test("what an assistant read is told too, and every name leads to what it stands for", async () => {
  const app = await start();
  const page = () => app.keyboard.press("a");
  await page();
  expect(app.count("text:/^I looked through/")).toBe(1);
  expect(app.shows("label:/^Leslie Grant, Table manners/")).toBe(false);
  await app.press("7 emails");
  await app.press("label:/^Leslie Grant, Table manners/");
  expect(isOpen(app, "Table manners (urgent)")).toBe(true);

  await page();
  await app.press("role:link[invoice 118]");
  await app.waitFor(row("Invoice 118"));
  expect(app.value("label:Search")).toBe("invoice 118");
  // The page is still there behind what was found.
  await app.keyboard.press("escape");
  await app.press("role:link[Inbox]");
  expect(app.shows(row("Come to Beijing"))).toBe(true);

  await page();
  await app.press("label:/^Jonas Weber, jonas@/");
  expect(app.shows("label:Write to Them")).toBe(true);
});

test("an assistant is asked about letters in its own app, which is told how to read them", async () => {
  const here = JSON.stringify(["orca", "claude"].map((scheme) => ({ scheme, icon: null })));
  const app = await start(undefined, undefined, { "lihua-native": { "Apps.openers": async () => here } });
  const ask = async (name: string) => {
    await app.press("label:Ask an AI Assistant");
    await app.press(`label:/^Ask ${name}/`);
    // Until the menu is gone.
    await app.wait(200);
  };
  await app.press(row("Invoice 118"));
  const { id } = engine
    .threads({ view: "inbox", account: null, limit: 100 })
    .find((one) => one.subject === "Invoice 118")!;
  const words = `First read this email of mine with \`lihua --demo show ${id}\`. `;
  await ask("Claude");
  expect(app.openedUrls()).toEqual([`claude://code/new?q=${encodeURIComponent(words)}`]);
  // That one takes no words from outside.
  await ask("Orca");
  expect([app.openedUrls().at(-1), app.clipboard()]).toEqual(["orca://", words]);
  expect(app.shows("text:Copied. Paste it in Orca")).toBe(true);
  engine.setSettings({ agents: false });
  await app.waitUntil(() => !app.shows("label:Ask an AI Assistant"));
});

test("it is known which apps this computer has", async () => {
  const known = await engine.openers(["https", "lihua-nobody"]);
  expect(known.map(({ scheme }) => scheme)).toEqual(["https"]);
});

test("a link leads to its letter or draft", async () => {
  const app = await start();
  const { id, threadId } = draftTo("Invoice 118");
  await app.openWithUrl(`lihua://${threadId}.1`);
  expect([isOpen(app, "Invoice 118"), app.shows("label:Send")]).toEqual([true, false]);
  // Nor does the one lead anywhere that Microsoft sends a phone, unless somebody is signing in there.
  for (const nowhere of ["lihua://", "lihua://approved?code=theirs"]) {
    await app.openWithUrl(nowhere);
    expect([isOpen(app, "Invoice 118"), app.shows("text:That email is not here")]).toEqual([true, false]);
  }
  await app.openWithUrl("lihua://thr_nobody");
  expect(app.shows("text:That email is not here")).toBe(true);
  await app.openWithUrl(`lihua://${id}`);
  expect(app.shows("label:Send")).toBe(true);
});

test("a notification of a phone leads to an answer", async () => {
  const app = await start(undefined, "pixel");
  const { id } = engine.threads({ view: "inbox", account: null, limit: 100 }).find((it) => it.kind === "person")!;
  await app.openWithUrl("lihua://thr_nobody/reply");
  expect([app.shows("text:That email is not here"), app.shows("label:Send")]).toEqual([true, false]);
  await app.openWithUrl(`lihua://${id}/reply`);
  await app.waitFor("label:Send", patience);
});
