// What the system tells the user for Lihua, and when that goes away again.
import { expect, open, test } from "nsh/test";
import { engine, type Thread } from "../src/native";
import { patience, row, start } from "./start";

/** The app as it opens again, with the notifications that lay there when it was quit: what stands out in each. */
async function again(told: Thread[]) {
  const lying = new Map(told.map(({ id, subject }) => [id, subject]));
  let badge = 0;
  const app = await open("../App.tsx", {
    platform: "macos",
    width: 1240,
    height: 800,
    clock: {},
    storage: { told: JSON.stringify(told.map(({ id }) => ({ id, back: false }))) },
    modules: {
      nsh: {
        "Notifications.close": (id: string) => void lying.delete(id),
        "Notifications.setBadge": (count: number) => void (badge = count),
      },
      "lihua-native": {
        "Apps.notify": (id: string, _title: string, subtitle: string) => void lying.set(id, subtitle),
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
  expect(lying.get(read.id)).toBe(read.subject);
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
  await app.waitUntil(() => inbox().length === 1, patience);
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
