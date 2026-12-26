// Who may write, and what is known of them.
import { expect, test } from "nsh/test";
import { engine } from "../src/native";
import { placeOf, row, start } from "./start";

test("someone new is let in from their letter", async () => {
  const app = await start();
  await app.press(row("Are you the Li Hua?"));
  expect(placeOf("Are you the Li Hua?")).toBe(undefined);
  await app.press("label:Accept");
  expect(placeOf("Are you the Li Hua?")).toBe("inbox");
  expect(engine.contacts("yuki")[0].standing).toBe("known");
  // Their letter is still open, and can be answered now.
  await app.keyboard.press("enter");
  expect(app.shows("label:Write…")).toBe(true);
});

test("somebody who was turned away is let in again in the settings, and that taken back", async () => {
  const app = await start();
  const [{ address }] = engine.threads({ view: "screener", account: null, limit: 1 });
  engine.block(address);
  await app.keyboard.press("mod+,");
  await app.press("label:/^Unblock, /");
  expect(engine.blocked()).toEqual([]);
  expect(app.shows("text:Unblock")).toBe(false);
  await app.press("label:Undo");
  expect(engine.blocked().map((one) => one.address)).toEqual([address]);
});

test("who is blocked takes only their own letters along", async () => {
  const app = await start();
  await app.press(row("Reading group: what next?"));
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "block");
  await app.keyboard.press("enter");
  await app.waitFor("text:/ is blocked/");
  expect(placeOf("Table manners (urgent)")).toBe(undefined);
  expect(placeOf("Reading group: what next?")).toBe("inbox");
  expect(app.shows("label:Reading group: what next?")).toBe(true);
});

test("somebody has the picture that was chosen for them until it is taken away", async () => {
  const app = await start();
  const dot = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
  app.onPick(() => [{ name: "tom.png", type: "image/png", data: new Uint8Array(Buffer.from(dot, "base64")) }]);
  const hasOne = async () => {
    await app.rightClick(row("Come to Beijing"));
    return app.menu()!.some(({ label }) => label === "Remove Sender’s Picture");
  };
  expect(await hasOne()).toBe(false);
  await app.chooseMenuItem("Choose Sender’s Picture…");
  expect(await hasOne()).toBe(true);
  await app.chooseMenuItem("Remove Sender’s Picture");
  expect(await hasOne()).toBe(false);
});
