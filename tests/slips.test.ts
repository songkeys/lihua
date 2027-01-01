// What assistants send: each letter counts down where the user sees it, who can read it and stop it. The letters are
// made up, as on the page of the settings for whoever works on Lihua.
import { expect, test } from "nsh/test";
import { engine } from "../src/native";
import { add, type App, greet, patience, row, start } from "./start";

/** Has an assistant send one, while the user is in the settings. */
async function assist(app: App) {
  await app.keyboard.press("mod+,");
  await app.press("role:tab[Devtools]");
  await app.press("label:Count Down, Email from an assistant");
  await app.waitFor(slip, patience);
}

const slip = "label:/^Claude Code to Amara Okafor, Saturday at the lake$/";
const stop = "label:Stop, Saturday at the lake";

test("what an assistant sends counts down over all apps, and can be read and stopped there", async () => {
  const app = await start();
  await assist(app);
  expect(app.windowIds()).toEqual(["main", "settings", "float"]);
  expect(app.shows("text:/^The weather looks good/")).toBe(false);
  await app.press(slip);
  expect(app.shows("text:/^The weather looks good/")).toBe(true);
  await app.press(stop);
  expect(app.shows("label:/^Not sent. It is in Drafts/")).toBe(true);
  await app.clock!.runFor(9000);
  expect(app.windowIds()).toEqual(["main", "settings"]);
  await app.window("settings").pressClose();
  await app.press("role:tab[/^Drafts/]");
  await app.press("label:/Saturday at the lake/ >> nth=0");
  expect(app.shows("label:Send")).toBe(true);
});

test("one that nobody stops leaves after its minute", async () => {
  const app = await start();
  // There is a page of that name.
  const sent = app.count("text:Sent");
  await assist(app);
  await app.clock!.fastForward(50_000);
  expect([app.shows("text:/^0:0\\d$/"), app.count("text:Sent")]).toEqual([true, sent]);
  await app.clock!.fastForward(11_000);
  expect([app.shows(stop), app.count("text:Sent")]).toEqual([false, sent + 1]);
  await app.clock!.runFor(6000);
  expect(app.windowIds()).toEqual(["main", "settings"]);
});

test("one that is thrown away while it counts down does not leave either once that is taken back", async () => {
  const app = await start();
  await assist(app);
  await app.window("settings").pressClose();
  await app.press("role:tab[/^Drafts/]");
  await app.press("label:/^Claude Code is sending this. It leaves in 0:/");
  await app.press("label:Delete Draft");
  await app.press("text:Undo");
  expect(app.shows("label:/^Claude Code drafted this for you. It is not sent yet/")).toBe(true);
});

test("where nothing can lie over other apps it lies in the main window, and the system tells whoever is not there", async () => {
  const told: unknown[] = [];
  const answer = () => {
    engine.openSample(false, "Hello", "Hello");
    return { answer: { mailbox: "own" } };
  };
  const show = ({ title, actions }: { title: string; actions?: unknown }) => Boolean(told.push([title, actions]));
  const app = await greet(answer, undefined, "linux", { nsh: { "Notifications.show": show } });
  await add(app);
  await app.type("label:My email is", "hua@gmail.com");
  await app.type("label:app password", "abcdefghijklmnop");
  await app.press("label:Add Account");
  await app.waitFor(row("Come to Beijing"), patience);
  await assist(app);
  expect(app.windowIds()).toEqual(["main", "settings"]);
  expect(told).toEqual([["Claude Code to Amara Okafor", [{ id: "stop", label: "Stop" }]]]);
});
