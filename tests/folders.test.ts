// The user's folders: what goes into them, and how they are made, renamed and deleted.
import { expect, test } from "nsh/test";
import { engine } from "../src/native";
import { type App, placeOf, row, start } from "./start";

const folders = () => Object.fromEntries(engine.accounts().map(({ label, folders }) => [label, folders]));
const LETTER = "Table manners (urgent)";

/** Asks where a letter goes, from its row. */
async function ask(app: App) {
  await app.rightClick(row(LETTER));
  await app.press("role:menuitem[Move to Folder…]");
}

test("a letter goes into one of the user's folders and out of the inbox, and is found there", async () => {
  const app = await start();
  await app.press(row(LETTER));
  await app.keyboard.press("v");
  await app.press("role:option[Pen pals]");
  expect(placeOf(LETTER)).toBe("done");
  await app.press("role:tab[Folders]");
  await app.press("role:menuitemradio[Pen pals]");
  expect(app.shows(row(LETTER))).toBe(true);
  // Chosen again, it takes the letter out.
  await ask(app);
  await app.press("role:option[Pen pals]");
  expect(app.shows(row(LETTER))).toBe(false);
});

test("a letter goes into a folder that is made for it, unless there is one of that name", async () => {
  const app = await start();
  await ask(app);
  await app.type("label:Which folder?", "Dinners");
  await app.press("role:option[Create “Dinners”]");
  expect(placeOf(LETTER)).toBe("done");
  expect(folders()).toMatchObject({ Personal: ["Dinners", "Pen pals", "Receipts", "Travel"] });
  await app.press("role:tab[Folders]");
  await app.press("role:menuitemradio[Dinners]");
  await ask(app);
  await app.type("label:Which folder?", "PEN");
  // What it begins with is enough to choose it, but not for it to be the one.
  expect(app.shows("role:option[Create “PEN”]")).toBe(true);
  await app.type("label:Which folder?", " PALS");
  expect(app.shows("role:option[Create “PEN PALS”]")).toBe(false);
  await app.keyboard.press("enter");
  expect(folders()).toMatchObject({ Personal: ["Dinners", "Pen pals", "Receipts", "Travel"] });
  const there = engine.threads({ view: { folder: "Pen pals" }, account: null, limit: 100 });
  expect(there.map(({ subject }) => subject)).toContain(LETTER);
});

test("a folder is made, called something else and deleted, and what was in it is kept", async () => {
  const app = await start();
  await app.press("role:tab[Folders]");
  await app.press("role:menuitem[New Folder…]");
  await app.type("label:Folder name", "Dinners");
  await app.keyboard.press("enter");
  expect(app.shows("role:button[Dinners]")).toBe(true);
  expect(folders()).toMatchObject({ Personal: ["Dinners", "Pen pals", "Receipts", "Travel"] });

  await app.press("role:button[Dinners]");
  await app.press("role:menuitem[Rename Folder…]");
  const call = async (name: string) => {
    await app.clear("label:Folder name");
    await app.type("label:Folder name", name);
  };
  await call("pen pals");
  expect(app.enabled("role:button[Rename]")).toBe(false);
  await call("Evenings");
  await app.press("role:button[Rename]");
  expect(app.shows("role:button[Evenings]")).toBe(true);

  await app.press("role:tab[/^Inbox/]");
  await ask(app);
  await app.press("role:option[Evenings]");
  await app.press("role:tab[Folders]");
  await app.press("role:menuitemradio[Evenings]");
  await app.press("role:button[Evenings]");
  app.onDialog(({ title }) => (title === "Delete “Evenings”?" ? "Delete Folder" : null));
  await app.press("role:menuitem[Delete Folder…]");
  await app.waitUntil(() => !app.shows("role:button[Evenings]"));
  expect(folders()).toMatchObject({ Personal: ["Pen pals", "Receipts", "Travel"] });
  expect(placeOf(LETTER)).toBe("done");
});
