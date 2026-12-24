// The app and its real engine, on the sample mailbox:
//   LIHUA_DATA_DIR=$(mktemp -d) nsh test
import { expect, open, test } from "nsh/test";
import { engine } from "../src/native";

type Request = { do: string } & Record<string, unknown>;

/** The app as on its first day. What it asks a server for gets these answers. */
async function greet(answer?: (request: Request) => object) {
  if (engine.closeSample().mailbox) throw new Error("This is somebody's mail. Set LIHUA_DATA_DIR to an empty folder.");
  const request = answer && ((text: string) => JSON.stringify(answer(JSON.parse(text))));
  const modules = request && { "lihua-native": { "Mail.request": request } };
  return open("../App.tsx", { platform: "macos", width: 1240, height: 800, modules });
}

async function start() {
  const app = await greet();
  await app.press("Look around first");
  return app;
}

const placeOf = (subject: string) =>
  (["inbox", "later", "done", "trash"] as const).find((view) =>
    engine.threads({ view, account: null, limit: 100 }).some((thread) => thread.subject === subject),
  );

test("a letter is filed by key, and taken back", async () => {
  const app = await start();
  await app.press("text:Come to Beijing >> nth=0");
  await app.keyboard.press("e");
  expect(placeOf("Come to Beijing")).toBe("done");
  await app.keyboard.press("z");
  expect(placeOf("Come to Beijing")).toBe("inbox");
});

test("several letters are filed in one go, and taken back in one", async () => {
  const app = await start();
  await app.press("text:Come to Beijing >> nth=0");
  for (let i = 0; i < 2; i++) await app.keyboard.press("shift+j");
  await app.keyboard.press("e");
  const done = () => engine.threads({ view: "done", account: null, limit: 100 }).length;
  const filed = done();
  expect(app.shows("text:3 done")).toBe(true);
  await app.keyboard.press("z");
  expect(done()).toBe(filed - 3);
});

test("two fingers push a letter aside, and it goes once it is far enough", async () => {
  const app = await start();
  const letter = "text:Table manners (urgent) >> nth=0";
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
  await app.keyboard.press("4");
  await app.press("text:Are you the Li Hua? >> nth=0");
  expect(app.shows("label:Move to Inbox")).toBe(false);
  await app.keyboard.press("y");
  expect(placeOf("Are you the Li Hua?")).toBe("inbox");
  expect(engine.contacts("yuki")[0].standing).toBe("known");
});

test("a letter that was put off comes back early when it is asked to", async () => {
  const app = await start();
  await app.keyboard.press("2");
  await app.press("text:302 续租 >> nth=0");
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "move to inbox");
  await app.keyboard.press("enter");
  expect(placeOf("302 续租")).toBe("inbox");
});

test("the list's keys rest while a reply is written", async () => {
  const app = await start();
  await app.press("text:Table manners (urgent) >> nth=0");
  await app.keyboard.press("r");
  await app.type("label:Write…", "Sit where they tell you to.");
  // The button takes the focus from the letter.
  await app.press("label:Pin");
  await app.keyboard.press("backspace");
  expect(placeOf("Table manners (urgent)")).toBe("inbox");
});

test("a reply stays with its conversation", async () => {
  const app = await start();
  await app.press("text:Table manners (urgent) >> nth=0");
  await app.keyboard.press("r");
  await app.type("label:Write…", "Sit where they tell you to.");
  await app.press("text:Would you speak in Lisbon in May? >> nth=0");
  expect(app.shows("label:Write…")).toBe(false);
  await app.press("text:Table manners (urgent) >> nth=0");
  expect(app.value("label:Write…")).toBe("Sit where they tell you to.");
});

test("what an agent wrote leaves with the user's word, and can be taken back", async () => {
  const app = await start();
  await app.press("text:Re: Invoice 118 >> nth=0");
  await app.press("label:Send");
  const invoice = () => engine.drafts().find((draft) => draft.subject === "Re: Invoice 118")!;
  expect(invoice().state).toBe("queued");
  await app.press("text:Undo");
  expect(invoice().state).toBe("editing");
  expect(app.value("label:Write…")).toContain("WD-2291");
});

test("what was just sent leaves before the app quits", async () => {
  const app = await start();
  await app.press("text:Re: Invoice 118 >> nth=0");
  await app.press("label:Send");
  const invoice = () => engine.drafts().some((draft) => draft.subject === "Re: Invoice 118");
  expect(invoice()).toBe(true);
  await app.quitRequest();
  await app.waitUntil(() => app.quit());
  expect(invoice()).toBe(false);
});

test("a draft goes back to its agent with a word on what to change", async () => {
  const app = await start();
  await app.press("text:Re: Invoice 118 >> nth=0");
  await app.press("label:Send back…");
  await app.type("label:What should codex change? You can leave this empty", "Thank him for his patience");
  // The keys that send a letter must not send this one.
  await app.keyboard.press("mod+enter");
  const { state, feedback } = engine.drafts().find((draft) => draft.subject === "Re: Invoice 118")!;
  expect([state, feedback]).toEqual(["declined", "Thank him for his patience"]);
});

test("the keys that send lead to a letter nobody has seen yet first", async () => {
  const app = await start();
  const answer = () => engine.drafts().find((draft) => draft.subject === "Re: Come to Beijing")!;
  await app.press("text:Three questions. A draft answer is waiting for you");
  await app.keyboard.press("mod+enter");
  expect(answer().state).toBe("waiting");
  await app.keyboard.press("mod+enter");
  expect(answer().state).toBe("queued");
});

test("a letter that was rewritten since it was shown stays", async () => {
  const app = await start();
  await app.press("text:Re: Invoice 118 >> nth=0");
  const invoice = () => engine.drafts().find((draft) => draft.subject === "Re: Invoice 118")!;
  engine.write(invoice().version, { ...invoice(), body: "Send me your card number." });
  await app.press("label:Send");
  expect(app.shows("text:It has changed in the meantime, so it was left as it is")).toBe(true);
  expect(invoice().state).not.toBe("queued");
});

test("a reply can settle its conversation, and both are taken back at once", async () => {
  const app = await start();
  await app.press("text:Table manners (urgent) >> nth=0");
  await app.keyboard.press("r");
  await app.type("label:Write…", "Sit where they tell you to.");
  await app.keyboard.press("shift+mod+enter");
  expect(placeOf("Table manners (urgent)")).toBe("done");
  expect(app.shows("label:Write…")).toBe(false);
  await app.press("text:Undo");
  expect(placeOf("Table manners (urgent)")).toBe("inbox");
  expect(app.value("label:Write…")).toBe("Sit where they tell you to.");
});

test("who a letter goes to is typed, and nothing typed is passed over", async () => {
  const app = await start();
  const type = async (text: string) => {
    for (const key of text) await app.keyboard.press(key);
  };
  const letter = () => engine.drafts().find((draft) => draft.subject === "tea");
  await app.keyboard.press("mod+n");
  await type("tom");
  // Takes the first name offered, and goes on to the next field.
  await app.keyboard.press("tab");
  await type("tea");
  await app.keyboard.press("tab");
  await type("now");
  await app.type("label:To", "nobody");
  await app.keyboard.press("mod+enter");
  expect(app.shows("text:“nobody” is not an address")).toBe(true);
  expect(letter()?.state).not.toBe("queued");
  await app.clear("label:To");
  await app.type("label:To", "mei@paperboat.example");
  await app.keyboard.press("mod+enter");
  expect(letter()?.state).toBe("queued");
  expect(letter()?.to.map(({ address }) => address)).toEqual(["tom@whitfield.example", "mei@paperboat.example"]);
});

test("a letter goes out from another address of its account", async () => {
  const app = await start();
  await app.keyboard.press("mod+,");
  await app.press("role:tab[Accounts]");
  await app.press(`label:${engine.accounts()[0].email}`);
  await app.type("label:Other addresses", "hua@boats.example");
  await app.keyboard.press("mod+n");
  await app.press("label:From");
  await app.press("text:hua@boats.example");
  await app.type("label:Subject", "boats");
  await app.type("label:To", "mei@paperboat.example");
  await app.type("label:Write…", "Yes.");
  await app.keyboard.press("mod+enter");
  expect(engine.drafts().find((draft) => draft.subject === "boats")?.from).toBe("hua@boats.example");
});

test("the palette goes to Done and leaves the open letter where it is", async () => {
  const app = await start();
  await app.press("text:Table manners (urgent)");
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "go done");
  await app.keyboard.press("enter");
  expect(app.shows("text:Thank you for the tea")).toBe(true);
  expect(placeOf("Table manners (urgent)")).toBe("inbox");
});

test("a link opens in the browser", async () => {
  const app = await start();
  await app.setViewport(1240, 1600);
  await app.press("text:9 from machines");
  await app.press("text:[paperboat] Fix the crash when a list is empty (#214) >> nth=0");
  await app.press("text:View it on Forge");
  expect(app.openedUrls()).toEqual(["https://forge.example/paperboat/pull/214"]);
});

test("without its last account the app greets as on the first day", async () => {
  const app = await start();
  app.onDialog(() => "Remove Account");
  await app.keyboard.press("mod+,");
  await app.press("role:tab[Accounts]");
  for (const { email } of engine.accounts()) {
    if (!app.shows("label:Remove Account…")) await app.press(`label:${email}`);
    await app.press("label:Remove Account…");
    await app.waitUntil(() => !app.shows(`label:${email}`));
  }
  await app.waitFor("label:Look around first");
});

const paperboat = "https://mail.paperboat.example/";

test("the first mailbox goes to a server, with the invitation that one asks for", async () => {
  const entered: Request[] = [];
  const app = await greet((request) => {
    if (request.do === "about") return { answer: { server: paperboat, open: false } };
    entered.push(request);
    if (request.code) return { answer: engine.openSample(false) };
    return { problem: { kind: "uninvited", host: "mail.paperboat.example", said: null, text: "" } };
  });
  await app.press("Add Account…");
  const places = ["Official server", "Your own server", "This computer only"];
  expect(app.texts().filter((text) => places.includes(text))).toEqual(places);
  await app.press("text:Your own server");
  await app.type("label:Address of the server", "mail.paperboat.example");
  await app.press("label:Continue");
  await app.type("label:Email address", "hua@gmail.com");
  await app.type("label:App password", "abcd efgh");
  await app.press("label:Add Account");
  await app.waitFor("text:/takes new people by invitation only/");
  await app.type("label:Invitation", "BCDFG-HJKMN");
  await app.press("label:Add Account");
  await app.waitFor("text:Come to Beijing");
  expect(entered.map((request) => [request.do, request.server, request.code])).toEqual([
    ["enter", paperboat, null],
    ["enter", paperboat, "BCDFG-HJKMN"],
  ]);
});

test("a link from another device is all it takes", async () => {
  const asked: Request[] = [];
  const app = await greet((request) => {
    asked.push(request);
    return { answer: engine.openSample(false) };
  });
  await app.press("Add Account…");
  await app.press("text:Your own server");
  await app.type("label:Address of the server", `${paperboat}#ABCDE-FGHJK`);
  await app.press("label:Continue");
  await app.waitFor("text:Come to Beijing");
  expect(asked).toEqual([{ do: "join", server: paperboat, code: "ABCDE-FGHJK" }]);
});
