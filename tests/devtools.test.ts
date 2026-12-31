// What whoever works on Lihua tries out on a page of its settings.
import { expect, test } from "nsh/test";
import { engine } from "../src/native";
import { type App, patience, placeOf, row, start } from "./start";

async function devtools(app: App) {
  await app.keyboard.press("mod+,");
  await app.press("role:tab[Devtools]");
}

/** Has servers answer what is called this on the page. */
async function answer(app: App, what: string) {
  await app.press("label:What servers answer then");
  await app.press(`text:${what}`);
}

test("the first day begins anew, and the mail and the choices from before come back as they were", async () => {
  const app = await start();
  await app.press(row("Come to Beijing"));
  await app.keyboard.press("e");
  expect(placeOf("Come to Beijing")).toBe("done");
  await devtools(app);
  await answer(app, "Refuse the password");
  await app.press("Start Over");
  await app.waitFor("label:Try with Sample Emails", patience);
  expect(engine.accounts).toThrow();
  await app.press("role:tab[General]");
  await app.press("label:Dark");
  await app.press("role:tab[Devtools]");

  await app.press("Add Email Account…");
  await app.press("label:Continue");
  await app.waitFor("label:My email is", patience);
  await app.type("label:My email is", "hua@gmail.com");
  await app.type("label:app password", "abcdefghijklmnop");
  await app.press("label:Add Account");
  await app.waitFor("text:/Gmail did not take this app password/", patience);
  await answer(app, "Let everybody in");
  await app.press("label:Add Account");
  // What they are signing in to would come to their own mail.
  expect(app.enabled("Back to My Mail")).toBe(false);
  // The letter that was dealt with is new to whoever begins.
  await app.waitFor(row("Come to Beijing"), patience);
  expect(placeOf("Come to Beijing")).toBe("inbox");

  await app.press("Back to My Mail");
  await app.waitUntil(() => !app.shows("Back to My Mail"), patience);
  expect(placeOf("Come to Beijing")).toBe("done");
  await app.press("role:tab[General]");
  expect(app.accessibility("role:radio[System]")?.checked).toBe("true");
});

test("made-up mail is told of in the window that one is in", async () => {
  const app = await start();
  await devtools(app);
  await app.press("label:In Lihua, Sign-in code");
  await app.waitFor("label:Copy code 482 913 from Paper Boat", patience);
});
