// The app and its real engine, on the sample mailbox. `scripts/test.sh` runs all of its tests, and this one of them:
//   LIHUA_DATA_DIR=$(mktemp -d) nsh test tests/letters.test.ts --filter "pinned"
import { open, type OpenOptions } from "nsh/test";
import { engine } from "../src/native";

export type Request = { do: string } & Record<string, unknown>;

type Answer = (request: Request) => object | Promise<object>;

/**
 * A busy computer takes its time to start the app, and to write the sample to its disk. And what is sent leaves by the
 * engine's clock, which the app's runs ahead of.
 */
export const patience = { timeout: 20_000 };

/** What the app is opened on: how large that is, and what its system keeps free. */
const devices = {
  macos: { platform: "macos", width: 1240, height: 800 },
  linux: { platform: "linux", width: 1240, height: 800 },
  /** One in English whose dates, numbers and hours are set to be as they are in China. */
  windows: {
    platform: "windows",
    width: 1240,
    height: 800,
    locale: "zh-CN",
    localeSettings: { languages: ["en-US", "zh-CN"] },
  },
  iphone: { platform: "ios", width: 402, height: 874, safeArea: { top: 62, right: 0, bottom: 34, left: 0 } },
  pixel: { platform: "android", width: 411, height: 923, safeArea: { top: 52, right: 0, bottom: 24, left: 0 } },
  ipad: { platform: "ios", width: 820, height: 1180, safeArea: { top: 32, right: 0, bottom: 20, left: 0 } },
  /** One that folds, shut. It keeps a column free at the right, also once it is open. */
  duo: { platform: "ios", width: 466, height: 678, safeArea: { top: 0, right: 84, bottom: 34, left: 0 } },
} satisfies Record<string, OpenOptions>;
type Device = keyof typeof devices;

/** The app as on its first day. What it asks a server for gets these answers, and `stand` in for parts of the system. */
export async function greet(
  answer?: Answer,
  clipboard?: string,
  device: Device = "macos",
  stand?: OpenOptions["modules"],
) {
  if (engine.closeSample().mailbox) throw new Error("This is somebody's mail. Set LIHUA_DATA_DIR to an empty folder.");
  const request = answer && (async (text: string) => JSON.stringify(await answer(JSON.parse(text))));
  // Which assistants there are on this computer is none of a test's business.
  const native = { "Apps.openers": async () => "[]", ...(request && { "Mail.request": request }) };
  const modules = { ...stand, "lihua-native": { ...native, ...stand?.["lihua-native"] } };
  const storage = { letterKeys: "yes" };
  // Its clock is moved by the steps themselves, so none of them has to wait until everything lies still.
  const app = await open("../App.tsx", { ...devices[device], modules, storage, clipboard, clock: {} });
  await app.waitFor("label:Try with Sample Emails", patience);
  return app;
}

export async function start(answer?: Answer, device?: Device, stand?: OpenOptions["modules"]) {
  const app = await greet(answer, undefined, device, stand);
  await app.press("Try with Sample Emails");
  await app.waitFor(row("Come to Beijing"), patience);
  // The letter that greets lies over the list until it has left.
  await app.waitUntil(() => !app.shows("label:Try with Sample Emails"), patience);
  app.clock!.setSystemTime(Date.now());
  return app;
}

export type App = Awaited<ReturnType<typeof start>>;

/** Has the sheet ask for the first mailbox, whose mail is to stay on this device. */
export async function add(app: App) {
  await app.press("Add Email Account…");
  await app.press("text:This device");
  await app.press("label:Continue");
}

/** A letter in the list, which comes before the one that is open. */
export const row = (subject: string) => `label:/, ${subject.replace(/[()?#[\]]/g, "\\$&")}, / >> nth=0`;

/** What the bank writes, which names a month. */
export const statement = () =>
  engine.threads({ view: "inbox", account: null, limit: 100 }).find(({ address }) => address.startsWith("statements"))!
    .subject;

/** Shows the letters too that came before today, which are folded away. How many these are goes by the hour. */
export async function unfold(app: App) {
  for (const more = "text:/^Show \\d+ more$/ >> nth=0"; app.shows(more);) await app.press(more);
}

/** Whether it is the letter that lies open. */
export const isOpen = (app: App, subject: string) => app.accessibility(row(subject))?.selected === true;

export const placeOf = (subject: string) =>
  (["inbox", "later", "done", "trash"] as const).find((view) =>
    engine.threads({ view, account: null, limit: 100 }).some((thread) => thread.subject === subject),
  );

export const draftTo = (subject: string) => engine.drafts().find((draft) => draft.subject === `Re: ${subject}`)!;
