// A signature that is HTML lies there as a page, and the headless runner shows none.
import { expect, open, test } from "nsh/test";

test("a signature of the user's own HTML takes the room it needs, and a press on it offers the others", async () => {
  const app = await open("../../App.tsx", { width: 1240, height: 800, storage: { language: "en" } });
  await app.press("label:Try with Sample Emails");
  await app.waitFor("label:/, The tabby downstairs, / >> nth=0", { timeout: 20_000 });
  await app.keyboard.press("mod+,");
  await app.press("role:tab[Signatures]");
  await app.press("label:New Signature…");
  await app.press("label:HTML");
  await app.type("label:HTML >> nth=0", `<div style="height:120px">By <b>pigeon</b></div>`);
  await app.press("label:Save");
  await app.window("settings").pressClose();

  await app.keyboard.press("mod+n");
  await app.press("label:Signature, No Signature");
  await app.press("label:By pigeon");
  const signature = "label:Signature, By pigeon";
  const height = () => app.layout(signature)?.height ?? 0;
  await app.waitUntil(() => height() > 120);
  expect(height()).toBeLessThan(170);
  await app.press(signature);
  await app.press("label:No Signature");
  await app.waitFor("label:Signature, No Signature");
});
