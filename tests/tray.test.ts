// What becomes of Lihua once its window is closed, where there is no Dock.
import { expect, test } from "nsh/test";
import { engine } from "../src/native";
import { greet, patience, row } from "./start";

test("without a window it goes on and says so once, unless the user wants it to end there", async () => {
  const told: string[] = [];
  const add = () => {
    engine.openSample(false, "Hello", "Hello");
    return { answer: { mailbox: "own" } };
  };
  const app = await greet(add, undefined, "linux", {
    nsh: { "Notifications.show": ({ title }: { title: string }) => Boolean(told.push(title)) },
  });
  await app.press("Add Email Account…");
  await app.type("label:My email is", "hua@gmail.com");
  await app.type("label:app password", "abcdefghijklmnop");
  await app.press("label:Add Account");
  await app.waitFor(row("Come to Beijing"), patience);
  await app.window("main").pressClose();
  await app.reopen();
  await app.window("main").pressClose();
  expect([app.windowIds(), app.quit(), told]).toEqual([[], false, ["Lihua is still running"]]);

  await app.reopen();
  await app.keyboard.press("mod+,");
  await app.press("label:Keep running when the window is closed");
  await app.window("settings").pressClose();
  // Once the app has quit, its clock cannot be moved any more.
  app.clock!.pause();
  await app.window("main").pressClose();
  await app.waitUntil(() => app.quit(), patience);
});
