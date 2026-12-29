// Letters as their senders laid them out. The headless runner shows no pages.
import { open, test } from "nsh/test";

test("what is looked for on a page is found where it stands there, and comes into view", async () => {
  const app = await open("../../App.tsx", { width: 1240, height: 800, storage: { language: "en" } });
  const patience = { timeout: 20_000 };
  await app.waitFor("label:Try with Sample Emails", patience);
  await app.press("Try with Sample Emails");
  const letter = "label:/, Nobody writes letters any more/ >> nth=0";
  await app.waitFor(letter, patience);
  await app.press(letter);
  const top = () => app.layout("role:header[/^Nobody writes letters any more/]")!.y;
  const before = top();
  await app.keyboard.press("mod+f");
  await app.keyboard.press("mod+f");
  await app.type("label:Find in this email", "about the glove");
  await app.waitUntil(() => app.accessibility("label:/Tell them about the glove/")?.selected === true);
  await app.waitUntil(() => top() < before - 200);
});
