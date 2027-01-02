// Adding mailboxes, and taking them away.
import { expect, test } from "nsh/test";
import { engine, type Hosts } from "../src/native";
import { add, greet, type Request, row, start } from "./start";

test("an address is finished by a press, and a refused code says what to do", async () => {
  const tried: Request[] = [];
  // As the page shows it, in groups of four.
  const copied = "abcd efgh ijkl mnop";
  const app = await greet((request) => {
    tried.push(request);
    if (tried.length > 1) return { answer: engine.openSample(false, "Hello", "Hello") };
    return { problem: { kind: "password", host: "imap.gmail.com", said: null, text: "" } };
  }, copied);
  await add(app);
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
  await add(app);
  await app.type("label:My email is", "hua@paperboat.example");
  await app.press("label:Continue");
  await app.waitFor("text:/There is no connection right now/");
  await app.press("label:Close");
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
  await add(app);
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
  await add(app);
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
  const { imap, smtp } = (asked[1] as unknown as { account: { server: Hosts } }).account.server;
  expect([imap.host, smtp.host]).toEqual(["imap", "smtp"]);
});

const at = (domain: string): Hosts => ({
  username: "",
  imap: { host: `imap.${domain}`, port: 993, security: "tls" },
  smtp: { host: `smtp.${domain}`, port: 465, security: "tls" },
  keepsSent: false,
});

test("a password goes to the service it was typed for, and to no other", async () => {
  const tried: { email: string; server: Hosts }[] = [];
  const app = await greet((request) => {
    if (request.do === "findServer") {
      const name = String(request.email).split("@")[1];
      return { answer: { name, hosts: at(name), passwordPage: null, words: null, company: false, approval: null } };
    }
    tried.push(request.account as (typeof tried)[0]);
    return { problem: { kind: "password", host: "imap.paperboat.example", said: "LOGIN failed", text: "" } };
  });
  const refused = "text:/paperboat.example did not take this password/";
  await add(app);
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

/** Has somebody sign in at Microsoft, as far as the app sees it: they are back once `come` is called. */
function outlook(other: (request: Request) => object) {
  const asked: Request[] = [];
  let back: (answer: object) => void;
  const them = { id: null, email: "hua@outlook.com", name: "Li Hua", password: "a token", server: { microsoft: {} } };
  return {
    asked,
    them,
    /** With what is different about them from what they had said. */
    come: (as: object = {}) => back({ answer: { ...them, ...as } }),
    answer(request: Request) {
      asked.push(request);
      if (request.do === "microsoftPage") return { answer: `https://microsoft.example/${String(request.email)}` };
      // On a phone they are back before that is asked.
      if (request.link && request.do === "fromMicrosoft") return { answer: them };
      if (request.do === "fromMicrosoft") return new Promise<object>((answer) => (back = answer));
      if (request.do === "leaveMicrosoft") back({ answer: null });
      return other(request);
    },
  };
}

test("whoever has their mail at Microsoft signs in there, and may think better of it", async () => {
  const { asked, them, come, answer } = outlook(() => ({ answer: engine.openSample(false, "Hello", "Hello") }));
  const app = await greet(answer);
  await add(app);
  await app.type("label:My email is", "hua");
  await app.press("@outlook.com");
  await app.press("label:Sign In with Microsoft");
  await app.waitFor("text:/has opened in your browser/");
  await app.press("label:Open the Page Again");
  const page = "https://microsoft.example/hua@outlook.com";
  expect(app.openedUrls()).toEqual([page, page]);
  await app.press("label:Cancel");
  await app.waitFor("label:Sign In with Microsoft");
  await app.press("label:Sign In with Microsoft");
  await app.waitUntil(() => app.openedUrls().length === 3);
  // They are somebody else there than they have said here.
  come({ email: "mei@outlook.com" });
  await app.waitFor("label:mei@outlook.com is here");
  await app.waitFor(row("Come to Beijing"));
  expect(asked.at(-1)).toEqual({ do: "signIn", account: { ...them, email: "mei@outlook.com" } });
});

test("on a phone the page at Microsoft lies over the app, which goes on once they are done with it", async () => {
  const { asked, them, answer } = outlook(() => ({ answer: engine.openSample(false, "Hello", "Hello") }));
  const pages: object[] = [];
  let close!: (link: string | null) => void;
  const openAuthSession = (page: object) => {
    pages.push(page);
    return new Promise((link) => (close = link));
  };
  const system = { "nsh-oauth2": { "OAuth2.openAuthSession": openAuthSession } };
  const app = await greet(answer, undefined, "iphone", system);
  await add(app);
  await app.type("label:My email is", "hua@outlook.com");
  await app.press("label:Sign In with Microsoft");
  await app.waitUntil(() => pages.length === 1);
  expect(pages).toEqual([{ url: "https://microsoft.example/hua@outlook.com", callbackScheme: "lihua" }]);
  // They think better of it.
  close(null);
  await app.waitFor("label:Sign In with Microsoft");
  await app.press("label:Sign In with Microsoft");
  await app.waitUntil(() => pages.length === 2);
  close("lihua://approved?code=theirs");
  await app.waitFor(row("Come to Beijing"));
  const page = { do: "microsoftPage", email: "hua@outlook.com", link: "lihua://approved" };
  const back = { do: "fromMicrosoft", link: "lihua://approved?code=theirs" };
  expect(asked).toEqual([page, page, back, { do: "signIn", account: them }]);
});

test("whoever has been at Microsoft does not go there again only because a server asks for something", async () => {
  const { asked, come, answer } = outlook((request) => {
    if (request.do === "about") return { answer: { server: paperboat, open: false } };
    if (request.code) return { answer: engine.openSample(false, "Hello", "Hello") };
    return { problem: { kind: "uninvited", host: "mail.paperboat.example", said: null, text: "" } };
  });
  const app = await greet(answer);
  await app.press("Add Email Account…");
  await app.press("text:Your own server");
  await app.type("label:Address of the server", "mail.paperboat.example");
  await app.press("label:Continue");
  await app.type("label:My email is", "hua@outlook.com");
  await app.press("label:Sign In with Microsoft");
  await app.waitUntil(() => app.openedUrls().length === 1);
  come();
  await app.waitFor("text:/takes new people by invitation only/");
  await app.type("label:My invitation is", "BCDFG-HJKMN");
  await app.press("label:Add Account");
  await app.waitFor(row("Come to Beijing"));
  expect(asked.map((request) => request.do)).toEqual(["about", "microsoftPage", "fromMicrosoft", "enter", "enter"]);
});

test("where a company may want to be asked, there is a link for whoever decides that", async () => {
  const approval = "https://microsoft.example/approval";
  const { asked, answer } = outlook(() => ({
    answer: { name: "Microsoft 365", hosts: null, passwordPage: null, words: null, company: true, approval },
  }));
  const app = await greet(answer);
  await add(app);
  await app.type("label:My email is", "hua@paperboat.example");
  await app.press("label:Continue");
  await app.press("label:Copy Link");
  expect(app.clipboard()).toBe(approval);
  // They were not sent anywhere without having read that.
  expect([asked.map((request) => request.do), app.openedUrls()]).toEqual([["findServer"], []]);
});

test("whoever gets no app password from Google is told why, and whom to ask at a company", async () => {
  const approval = "https://google.example/imap";
  const workspace = { name: "Google Workspace", hosts: at("gmail.com"), words: "google", company: true, approval };
  const app = await greet((request) =>
    request.do === "findServer"
      ? { answer: { ...workspace, passwordPage: "https://google.example/apppasswords" } }
      : { problem: { kind: "password", host: "imap.gmail.com", said: "IMAP access is disabled", text: "" } },
  );
  await add(app);
  await app.type("label:My email is", "hua@gmail.com");
  await app.press("label:Can’t get one?");
  expect([app.shows("text:/^With Advanced Protection/"), app.shows("label:Copy Link")]).toEqual([true, false]);

  await app.clear("label:My email is");
  await app.type("label:My email is", "hua@paperboat.example");
  await app.press("label:Continue");
  await app.press("label:Can’t get one?");
  await app.press("label:Copy Link");
  expect([app.clipboard(), app.shows("text:/^With Advanced Protection/")]).toEqual([approval, false]);
  // It may be no fault of theirs that it does not work.
  await app.type("label:app password", "abcdefghijklmnop");
  await app.press("label:Add Account");
  await app.waitFor("text:/an administrator may also keep mail apps out/");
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
  await app.press("text:Your own server");
  await app.type("label:Address of the server", `${paperboat}link#ABCDE-FGHJK`);
  await app.press("label:Continue");
  await app.waitFor(row("Come to Beijing"));
  expect(asked).toEqual([{ do: "join", server: "https://mail.paperboat.example", code: "ABCDE-FGHJK" }]);
});

test("a phone that has read the code of another device asks before it is linked", async () => {
  const asked: Request[] = [];
  const answer = (request: Request) => {
    asked.push(request);
    return { answer: engine.openSample(false, "Hello", "Hello") };
  };
  const app = await greet(answer, undefined, "iphone");
  await app.openWithUrl(`lihua://link?${encodeURIComponent(`${paperboat}link#ABCDE-FGHJK`)}`);
  await app.waitFor("text:/^If your other device shows this same code/");
  expect(asked).toEqual([]);
  await app.press("label:Link");
  await app.waitFor(row("Come to Beijing"));
  expect(asked).toEqual([{ do: "join", server: "https://mail.paperboat.example", code: "ABCDEFGHJK" }]);
});

const lihua = "https://lihua.app/";

test("the first mail goes to lihua.app, unless one chooses otherwise", async () => {
  const asked: Request[] = [];
  const app = await greet((request) => {
    asked.push(request);
    if (request.do === "about") return { answer: { server: lihua, open: true } };
    return { answer: engine.openSample(false, "Hello", "Hello") };
  });
  await app.press("Add Email Account…");
  await app.keyboard.press("enter");
  await app.type("label:My email is", "hua@gmail.com");
  await app.type("label:app password", "abcdefghijklmnop");
  await app.press("label:Add Account");
  await app.waitFor(row("Come to Beijing"));
  expect(asked.map((request) => [request.do, request.server, request.who])).toEqual([
    ["about", "https://lihua.app", undefined],
    ["enter", lihua, "anybody"],
  ]);
});

test("where lihua.app does not get through, one can begin without it", async () => {
  const asked: string[] = [];
  let there = false;
  const app = await greet((request) => {
    asked.push(request.do);
    const silent = (host: string) => ({ problem: { kind: "unreachable", host, said: null, text: "" } });
    if (request.do === "about") return there ? { answer: { server: lihua, open: true } } : silent("lihua.app");
    if (request.do === "enter") return silent("imap.gmail.com");
    return { answer: engine.openSample(false, "Hello", "Hello") };
  });
  await app.press("Add Email Account…");
  await app.press("label:Continue");
  await app.waitFor("text:/^lihua.app does not answer.*“This device”/");
  there = true;
  await app.press("label:Continue");
  await app.type("label:My email is", "hua@gmail.com");
  await app.type("label:app password", "abcdefghijklmnop");
  await app.press("label:Add Account");
  await app.waitFor("text:/^Gmail does not answer.*“This device”/");
  await app.press("label:Change…");
  await app.press("text:This device");
  await app.press("label:Continue");
  // What was filled in is still there.
  await app.press("label:Add Account");
  await app.waitFor(row("Come to Beijing"));
  expect(asked).toEqual(["about", "about", "enter", "signIn"]);
});

test("one goes back on the sheet a step at a time", async () => {
  const app = await greet(() => ({ answer: { server: lihua, open: true } }));
  await app.press("Add Email Account…");
  await app.press("label:Sign In…");
  await app.press("label:Use a Code…");
  expect(app.shows("text:Enter the code")).toBe(true);
  for (const step of ["label:My email is", "text:Where to keep mail", "label:Try with Sample Emails"]) {
    await app.keyboard.press("escape");
    expect(app.shows(step)).toBe(true);
  }
});

test("whoever was here before is not somebody new without a word when their mailbox lets nobody in", async () => {
  const entered: Request[] = [];
  const app = await greet((request) => {
    if (request.do === "about") return { answer: { server: lihua, open: true } };
    entered.push(request);
    if (request.who === "new") return { answer: engine.openSample(false, "Hello", "Hello") };
    return { problem: { kind: "shut", host: "lihua.app", said: null, text: "" } };
  });
  await app.press("Add Email Account…");
  await app.press("label:Sign In…");
  await app.type("label:My email is", "hua@gmail.com");
  await app.type("label:app password", "abcdefghijklmnop");
  await app.press("label:Sign In");
  await app.waitFor("text:/it is not allowed to sign you in/");
  await app.press("label:Start Fresh with Just This Mailbox");
  // Their name is asked for now, and has the focus.
  await app.keyboard.press("enter");
  await app.waitFor(row("Come to Beijing"));
  expect(entered.map((request) => [request.do, request.server, request.who])).toEqual([
    ["enter", lihua, "known"],
    ["enter", lihua, "new"],
  ]);
});

test("the mail of this computer moves to a server, and nothing can be done with it meanwhile", async () => {
  const moved: Request[] = [];
  const answers: ((answer: object) => void)[] = [];
  let there = false;
  const app = await greet((request) => {
    if (request.do === "about" && there) return { answer: { server: paperboat, open: false } };
    if (request.do === "about")
      return { problem: { kind: "unreachable", host: "mail.paperboat.example", said: null, text: "" } };
    if (request.do === "moveIn") {
      moved.push(request);
      return new Promise((answer) => answers.push(answer));
    }
    engine.openSample(false, "Hello", "Hello");
    return { answer: { mailbox: "own" } };
  });
  await add(app);
  await app.type("label:My email is", "hua@gmail.com");
  await app.type("label:app password", "abcdefghijklmnop");
  await app.press("label:Add Account");
  await app.waitFor(row("Come to Beijing"));
  await app.waitUntil(() => !app.shows("label:My email is"));

  await app.keyboard.press("mod+,");
  await app.press("role:tab[Devices]");
  await app.press("Move to a Server…");
  await app.press("text:Your own server");
  await app.type("label:Address of the server", "mail.paperboat.example");
  await app.press("label:Continue");
  await app.waitFor("text:/mail.paperboat.example does not answer/");
  there = true;
  await app.press("label:Continue");
  await app.type("label:My invitation is", "BCDFG-HJKMN");
  await app.press("label:Move My Mail");
  await app.waitFor("text:Getting ready…");
  const inbox = () => engine.counts(null).inbox;
  const before = inbox();
  await expect(app.press(row("Come to Beijing"))).rejects.toThrow("is covered");
  for (const key of ["escape", "e", "mod+k"]) await app.keyboard.press(key);
  // Somebody has the first mailbox there, who may be the user on another device or not.
  answers[0]({ problem: { kind: "shut", host: "mail.paperboat.example", said: null, text: "" } });
  await app.waitFor(`text:/has ${engine.accounts()[0].email} too/`);
  expect([app.shows("id:hold"), inbox()]).toEqual([false, before]);

  await app.press("label:Move Anyway");
  await app.waitUntil(() => answers.length === 2);
  answers[1]({ answer: { mailbox: "own" } });
  await app.waitFor("text:Your mail is on mail.paperboat.example now");
  const once = { do: "moveIn", server: paperboat, code: "BCDFG-HJKMN" };
  expect(moved).toEqual([
    { ...once, who: "anybody" },
    { ...once, who: "new" },
  ]);
  await app.waitUntil(() => !app.shows("label:My invitation is"));
  await app.press(row("Come to Beijing"));
});

test("without its last account the app greets as on the first day, and asks anew where mail is to be kept", async () => {
  const app = await greet((request) => {
    if (request.do === "removeAccount") return engine.removeAccount(String(request.id)).then((answer) => ({ answer }));
    engine.openSample(false, "Hello", "Hello");
    return { answer: { mailbox: "own" } };
  });
  await add(app);
  await app.type("label:My email is", "hua@gmail.com");
  await app.type("label:app password", "abcdefghijklmnop");
  await app.press("label:Add Account");
  await app.waitFor(row("Come to Beijing"));
  await app.waitUntil(() => !app.shows("label:My email is"));
  // A page is kept out of sight for whoever goes back to it, and its letter will be gone.
  await app.setViewport(1240, 1600);
  await app.press(row("Nobody writes letters any more (they do)"));
  await app.press(row("Come to Beijing"));

  app.onDialog(() => "Remove Account");
  await app.keyboard.press("mod+,");
  await app.press("role:tab[Accounts]");
  // One more is begun, and left as it is.
  await app.press("text:Add Email Account…");
  await app.keyboard.press("escape");
  for (const { email } of engine.accounts()) {
    if (!app.shows("text:Remove Account…")) await app.press(`text:${email}`);
    await app.press("text:Remove Account…");
    await app.waitUntil(() => !app.shows(`text:${email}`));
  }
  await app.waitFor("label:Try with Sample Emails");
  await app.press("Add Email Account… >> nth=0");
  expect(app.shows("text:Where to keep mail")).toBe(true);
});

const order = () => engine.accounts().map(({ label }) => label);
const [home, work, side] = ["lihua@letters", "hua@northlane", "lihua@paperboat"].map((name) => `text:${name}.example`);

test("the user puts their mailboxes into order, and a new letter leaves from the first", async () => {
  const app = await start();
  await app.keyboard.press("mod+,");
  await app.press("role:tab[Accounts]");
  await app.drag(side, home);
  expect(order()).toEqual(["Side project", "Personal", "Work"]);
  await app.drag(side, work);
  expect(order()).toEqual(["Personal", "Work", "Side project"]);
  // The same without dragging.
  await app.press(work);
  await app.press("label:Move Up, Work");
  expect(order()).toEqual(["Work", "Personal", "Side project"]);
  expect(app.accessibility("label:Move Up, Work")?.disabled).toBe(true);
  await app.keyboard.press("mod+n");
  expect(app.accessibility("label:Address it is sent from")?.value).toContain("hua@northlane.example");
});

test("on a phone a finger that has rested on a mailbox takes it along", async () => {
  const app = await start(undefined, "iphone");
  await app.press("label:More");
  await app.press("text:Settings");
  await app.press("text:Accounts");
  // One that moves at once moves the page.
  await app.drag(side, home);
  expect(order()).toEqual(["Personal", "Work", "Side project"]);
  await app.drag(side, home, { hold: 600 });
  expect(order()).toEqual(["Side project", "Personal", "Work"]);
});
