// Letters as their senders laid them out. The headless runner shows no pages.
import { expect, open, test } from "nsh/test";

test("what is looked for on a page is found where it stands there, and comes into view", async () => {
  const app = await open("../../App.tsx", { width: 1240, height: 800, storage: { language: "en" } });
  // The programs that show pages take long to start where they never ran before.
  const patience = { timeout: 30_000 };
  await app.waitFor("label:Try with Sample Emails", patience);
  await app.press("Try with Sample Emails");
  const letter = "label:/, Nobody writes letters any more/ >> nth=0";
  await app.waitFor(letter, patience);
  await app.press(letter);
  const header = "role:header[/^Nobody writes letters any more/]";
  await app.waitFor(header, patience);
  const top = () => app.layout(header)!.y;
  const before = top();
  await app.keyboard.press("mod+f");
  await app.keyboard.press("mod+f");
  await app.type("label:Find in this email", "about the glove");
  await app.waitUntil(() => app.accessibility("label:/Tell them about the glove/")?.selected === true, patience);
  await app.waitUntil(() => top() < before - 200, patience);
  // Where no page comes, the letter is shown in its words after a while.
  expect(app.shows("text:/I counted this week/")).toBe(false);
}, 120_000);
