// What letters end with.
import { expect, test } from "nsh/test";
import { engine } from "../src/native";
import { type App, patience, row, start } from "./start";

/** Has the first account end its letters with words of its own. */
function sign(body: string) {
  const signature = engine.signWith(null, { body, html: false, files: [] });
  engine.updateAccount(engine.accounts()[0].id, { signature });
  return signature;
}

async function settings(app: App) {
  await app.keyboard.press("mod+,");
  await app.press("role:tab[Signatures]");
}

test("a signature is written in the settings, and letters end with it until another one is picked", async () => {
  const app = await start();
  for (const { id } of engine.signatures()) engine.dropSignature(id);
  await settings(app);
  await app.press("label:New Signature…");
  await app.type("label:Write…", "Li Hua");
  await app.keyboard.press("enter");
  await app.keyboard.press("enter");
  await app.type("label:Write…", "By pigeon");
  await app.press("label:Save");
  // The first one is for all accounts. A line that was left empty stays so.
  const [first] = engine.signatures();
  expect([first.body, first.html, first.line]).toEqual(["Li Hua\n\n\u00a0\n\nBy pigeon", false, "Li Hua By pigeon"]);
  expect(engine.accounts().every(({ signature }) => signature === first.id)).toBe(true);
  // One may be HTML, which begins as what its words are.
  await app.press("label:New Signature…");
  await app.type("label:Write…", "Hua");
  await app.press("label:HTML");
  const page = app.value("label:HTML >> nth=0");
  expect(page).toContain("Hua</p>");
  await app.clear("label:HTML >> nth=0");
  await app.type("label:HTML >> nth=0", "<b>Hua</b>");
  await app.press("label:Save");
  const second = engine.signatures()[1];
  expect([second.body, second.html, second.line]).toEqual(["<b>Hua</b>", true, "Hua"]);
  await app.keyboard.press("mod+w");

  await app.keyboard.press("mod+n");
  await app.type("label:To", "mei@example.com");
  await app.type("label:Write…", "On Thursday.");
  const picked = () => engine.drafts().find(({ body }) => body === "On Thursday.")?.signature;
  const pick = async (from: string, to: string) => {
    await app.press(`label:Signature, ${from}`);
    await app.press(`label:${to}`);
    await app.waitFor(`label:Signature, ${to}`);
  };
  await pick("Li Hua By pigeon", "Hua");
  await app.waitUntil(() => picked() === second.id, patience);
  await pick("Hua", "No Signature");
  await app.waitUntil(() => picked() === "", patience);
  // What the account has anyway is not picked: it changes with the account.
  await pick("No Signature", "Li Hua By pigeon");
  await app.waitUntil(() => picked() === null, patience);
  engine.dropSignature(first.id);
  await app.waitFor("label:Signature, No Signature", patience);
});

test("a letter that is signed already is not signed again", async () => {
  const app = await start();
  sign("Yours by pigeon");
  await app.press(row("Table manners (urgent)"));
  await app.keyboard.press("r");
  const signed = (times: number) =>
    app.waitUntil(() => app.texts().filter((text) => text === "Yours by pigeon").length === times, patience);
  await signed(1);
  await app.type("label:Write…", "Sit where they tell you to.");
  await app.keyboard.press("enter");
  await app.type("label:Write…", "--");
  await signed(0);
});
