// What the system tells the user for Lihua, and when that goes away again.
import { expect, open, test } from "nsh/test";
import { engine, type Notice, type Thread } from "../src/native";
import { patience, row, start } from "./start";

/** What the system has of a notification. */
type Lying = { subject: string; buttons: string[]; face: string | null };

/** The app as it opens again, with the notifications that lay there when it was quit. */
async function again(told: Thread[], on: "macos" | "windows" | "linux" = "macos", desktop = {}) {
  const lying = new Map<string, Lying>();
  for (const { id, subject } of told) lying.set(id, { subject, buttons: [], face: null });
  let badge = 0;
  const app = await open("../App.tsx", {
    platform: on,
    width: 1240,
    height: 800,
    clock: {},
    storage: { told: JSON.stringify(told.map(({ id }) => ({ id, back: false }))) },
    modules: {
      "nsh/desktop": desktop,
      nsh: {
        "Notifications.close": (id: string) => void lying.delete(id),
        "Notifications.setBadge": (count: number) => void (badge = count),
        "Notifications.show": (it: { id: string; subtitle: string; icon: string; actions: { id: string }[] }) =>
          !!lying.set(it.id, { subject: it.subtitle, buttons: it.actions.map(({ id }) => id), face: it.icon ?? null }),
      },
      "lihua-native": {
        "Apps.openers": async () => JSON.stringify([{ scheme: "claude", icon: null }]),
        "Apps.notify": async (notice: string, face: string | null) => {
          const { id, subject, buttons } = JSON.parse(notice) as Notice;
          lying.set(id, { subject, buttons: buttons.map(({ id }) => id), face });
        },
      },
    },
  });
  return { app, lying, badge: () => badge };
}

const inbox = () => engine.threads({ view: "inbox", account: null, limit: 100 });

test("a notification goes once its letter was read or dealt with, and leaves the others there", async () => {
  engine.openSample(false, "Hello", "Hello");
  const unread = inbox().filter((thread) => thread.unread);
  const people = unread.filter(({ kind }) => kind === "person");
  const [read] = inbox().filter((thread) => !thread.unread && !thread.pinned);
  const machine = unread.find(({ kind }) => kind === "newsletter")!;
  const { app, lying } = await again([machine, ...people]);
  await app.window("main").pressClose();
  expect(lying.size).toBe(people.length + 1);
  engine.act({ to: "read" }, people);
  await app.waitUntil(() => lying.size === 1, patience);
  expect([...lying.keys()]).toEqual([machine.id]);

  // What is back was read before.
  engine.act({ to: "later", until: Date.now() + 500 }, [read]);
  await app.waitUntil(() => lying.size === 2, patience);
  expect(lying.get(read.id)?.subject).toBe(read.subject);
  engine.act({ to: "done" }, [machine, read]);
  await app.waitUntil(() => !lying.size, patience);
});

test("who is in Lihua is told there and not by the system, and gets to the letter from there", async () => {
  engine.openSample(false, "Hello", "Hello");
  const [first, second] = inbox().filter((thread) => !thread.unread && !thread.pinned);
  const { app, lying } = await again([]);
  const notice = ({ subject }: Thread) => `role:button[/${subject}, Back as you asked$/]`;
  engine.act({ to: "later", until: Date.now() + 500 }, [first]);
  await app.waitFor(notice(first), patience);
  await app.press(notice(first));
  await app.waitFor(`role:header[${first.subject}]`, patience);
  await app.waitUntil(() => !app.shows(notice(first)), patience);

  // Whoever is in the settings is told there, and only there.
  await app.keyboard.press("mod+,");
  engine.act({ to: "later", until: Date.now() + 500 }, [second]);
  await app.waitFor(notice(second), patience);
  expect([app.count(notice(second)), lying.size]).toEqual([1, 0]);
});

for (const on of ["macos", "windows", "linux"] as const) {
  test(`a notification has the face of whoever wrote, and offers what can be done about that (${on})`, async () => {
    engine.openSample(false, "Hello", "Hello");
    const one = (kind: Thread["kind"]) => inbox().find((thread) => thread.kind === kind && !thread.pinned)!;
    const them = [one("person"), one("invitation"), one("newsletter"), one("code")];
    const { app, lying } = await again([], on, { focusedWindow: null });
    engine.act({ to: "later", until: Date.now() + 500 }, them);
    await app.waitUntil(() => lying.size === 4, patience);
    const [person, invitation, newsletter, code] = them.map(({ id }) => lying.get(id)!);
    expect(person.buttons).toEqual(["ask", "reply", "done"]);
    expect(invitation.buttons).toEqual(["accepted", "tentative", "declined"]);
    expect(newsletter).toEqual({ subject: them[2].subject, buttons: ["done"], face: null });
    expect([code.subject, code.buttons]).toEqual([`Your code is ${them[3].code}`, on === "linux" ? [] : ["copy"]]);
    for (const { face } of [person, invitation]) expect(face?.startsWith("data:image/png;base64,")).toBe(true);
  });
}

test("what the user is told of can be dealt with right there", async () => {
  engine.openSample(false, "Hello", "Hello");
  const one = (kind: Thread["kind"]) => inbox().find((thread) => thread.kind === kind && !thread.pinned)!;
  const [letter, invitation] = [one("person"), one("invitation")];
  const { app } = await again([]);
  const told = ({ subject }: Thread) => app.shows(`role:button[/${subject}, Back as you asked$/]`);
  const back = async (thread: Thread) => {
    await app.waitUntil(() => !told(thread), patience);
    engine.act({ to: "later", until: Date.now() + 500 }, [thread]);
    await app.waitUntil(() => told(thread), patience);
  };
  await back(invitation);
  await app.press(`label:Accept, ${invitation.subject}`);
  const { thread, messages } = engine.thread(invitation.id);
  expect([thread.unread, messages.findLast(({ meeting }) => meeting)?.meeting?.answer]).toEqual([false, "accepted"]);

  await back(letter);
  await app.press(`label:Reply with Claude, ${letter.subject}`);
  const words = `Read this email of mine with \`lihua --demo show ${letter.id}\`, then answer it for me with \`lihua --demo reply\`. `;
  expect(app.openedUrls()).toEqual([`claude://code/new?q=${encodeURIComponent(words)}`]);

  await back(letter);
  await app.press(`label:Done, ${letter.subject}`);
  expect(engine.head(letter.id).place).toBe("done");
  await app.waitUntil(() => !told(letter), patience);
});

test("a letter in the window in front needs no telling, and others are told of there", async () => {
  engine.openSample(false, "Hello", "Hello");
  const [first, second] = inbox().filter((thread) => !thread.unread && !thread.pinned);
  const { app, lying } = await again([]);
  await app.press(row(first.subject));
  await app.keyboard.press("mod+o");
  expect(app.windowIds()).toEqual(["main", "mail 1"]);
  engine.act({ to: "later", until: Date.now() + 500 }, [first, second]);
  const notice = ({ subject }: Thread) => `role:button[/${subject}, Back as you asked$/]`;
  await app.waitFor(notice(second), patience);
  expect([app.count(notice(second)), app.shows(notice(first)), lying.size]).toEqual([1, false, 0]);
});

test("a mailbox that shall be quiet is not counted on the Dock either", async () => {
  engine.openSample(false, "Hello", "Hello");
  const { app, badge } = await again([]);
  const work = engine.accounts().find(({ label }) => label === "Work")!;
  engine.act(
    { to: "unread" },
    inbox().filter(({ accountId }) => accountId === work.id),
  );
  const { unread } = engine.counts(work.id);
  const all = engine.counts(null).unread;
  expect(unread > 0 && all > unread).toBe(true);
  await app.waitUntil(() => badge() === all, patience);
  await app.keyboard.press("mod+,");
  await app.press("role:tab[/Accounts/]");
  await app.press("role:button[/^Work/]");
  await app.press("label:Notifications");
  await app.press("Nothing");
  await app.waitUntil(() => badge() === all - unread, patience);
  expect(engine.accounts().map(({ notify }) => notify)).toEqual(["everything", "nothing", "everything"]);
});

test("what is back in an empty inbox opens by itself, and is told of until somebody has seen it", async () => {
  engine.openSample(false, "Hello", "Hello");
  const [alone] = inbox().filter((thread) => !thread.unread && !thread.pinned);
  engine.act({ to: "done" }, [...inbox(), ...engine.threads({ view: "screener", account: null, limit: 100 })]);
  const { app, lying } = await again([]);
  await app.window("main").pressClose();
  engine.act({ to: "later", until: Date.now() + 500 }, [alone]);
  await app.waitUntil(() => lying.has(alone.id), patience);
  await app.clock!.fastForward(1000);
  expect([...lying.keys()]).toEqual([alone.id]);
  await app.reopen();
  await app.waitUntil(() => !lying.size, patience);
});

test("a phone hears what the user has before them, and takes away what it told of that", async () => {
  const opened: (string | undefined)[] = [];
  const phone = { "lihua-native": { "Apps.tidy": (open?: string) => void opened.push(open) } };
  const app = await start(undefined, "pixel", phone);
  await app.waitUntil(() => opened.length > 0 && !opened.at(-1), patience);
  await app.press(row("Come to Beijing"));
  const { id } = inbox().find(({ subject }) => subject === "Come to Beijing")!;
  await app.waitUntil(() => opened.at(-1) === id, patience);
  app.setLifecycle("background");
  await app.waitUntil(() => !opened.at(-1), patience);
  app.setLifecycle("active");
  await app.waitUntil(() => opened.at(-1) === id, patience);
});
