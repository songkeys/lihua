// Who may write, and what is known of them.
import { expect, test } from "nsh/test";
import { engine } from "../src/native";
import { placeOf, row, start, statement, unfold } from "./start";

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
  await app.press("role:tab[Senders]");
  await app.press("label:/^Unblock, /");
  expect(engine.senders("blocked")).toEqual([]);
  expect(app.shows("text:Unblock")).toBe(false);
  await app.press("label:Undo");
  expect(engine.senders("blocked").map((one) => one.address)).toEqual([address]);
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

test("after a sender is blocked, the next letter to open is not another of theirs", async () => {
  const app = await start();
  await unfold(app);
  const [first, second] = ["Fix the crash when a list is empty", "All checks passed on main"];
  await app.press(`label:/, .*${first}/ >> nth=0`);
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "block sender");
  await app.keyboard.press("enter");
  await app.waitFor("text:/ is blocked/");
  expect([first, second].filter((subject) => app.shows(`label:/${subject}/`))).toEqual([]);
  expect(app.shows("label:/^Write back to/")).toBe(true);
});

test("everybody at a company is blocked at once, and let in again in the settings", async () => {
  const app = await start();
  const letters = ["Your sign-in code", "Out for delivery today"];
  // Not at the user's own, where their colleagues are.
  await app.rightClick(row("The pier, with the paper signs"));
  expect(app.shows("label:/^Block Everyone at/")).toBe(false);
  await app.keyboard.press("escape");
  await app.press(row(letters[0]));
  await app.press("label:Parcel Post, noreply@parcelpost.example");
  await app.press("Block Everyone at parcelpost.example");
  expect(letters.map(placeOf)).toEqual([undefined, undefined]);
  await app.press("label:Undo");
  expect(letters.map(placeOf)).toEqual(["inbox", "inbox"]);

  await app.rightClick(row(letters[0]));
  await app.press("label:Block Everyone at parcelpost.example");
  await app.keyboard.press("mod+,");
  await app.press("role:tab[Senders]");
  // They go by one name there, and not one by one as well.
  expect(app.shows("text:/@parcelpost.example/")).toBe(false);
  await app.press("label:Unblock, Everyone at parcelpost.example");
  expect(engine.senders("blocked")).toEqual([]);
});

test("whoever a letter names is a press away, with their address and what can be done about them", async () => {
  const app = await start();
  await app.press(row("Reading group: what next?"));
  await app.press("label:/Everybody on this email/ >> nth=0");
  await app.press("label:Peter Novak, peter@novak.example");
  await app.press("label:Copy Address");
  expect(app.clipboard()).toBe("peter@novak.example");
  await app.press("Block Sender");
  expect(engine.senders("blocked").map((one) => one.address)).toEqual(["peter@novak.example"]);
  // Only who wrote it takes a letter along.
  expect(placeOf("Reading group: what next?")).toBe("inbox");
  await app.press("label:Undo");
  expect(engine.senders("blocked")).toEqual([]);
  await app.press("label:Leslie Grant, leslie@grant.example >> nth=0");
  // The other card is gone by then.
  await app.wait(500);
  await app.press("Find Their Emails");
  await app.waitFor(row("Table manners (urgent)"));
  expect(app.shows(row("Come to Beijing"))).toBe(false);
});

test("somebody has the picture that was chosen for them until it is taken away", async () => {
  const app = await start();
  const dot = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
  app.onPick(() => [{ name: "tom.png", type: "image/png", data: new Uint8Array(Buffer.from(dot, "base64")) }]);
  await app.press(row("Come to Beijing"));
  const card = () => app.press("label:Tom Whitfield, tom@whitfield.example >> nth=0");
  await card();
  expect(app.shows("text:Remove Picture")).toBe(false);
  await app.press("Choose Picture…");
  await card();
  await app.press("Remove Picture");
  await card();
  expect(app.shows("text:Remove Picture")).toBe(false);
});

test("what priority senders write comes before all others, until they are none any more", async () => {
  const app = await start();
  const inbox = () => app.texts().join("\n");
  await app.rightClick(row("Table manners (urgent)"));
  await app.press("Prioritize Sender");
  // Whose it is wrote in another conversation too, and asks the user to a meeting.
  const all = /Priority\n3[^]*Table manners[^]*Reading group: Lu Xun[^]*what next[^]*Pinned[^]*Mei Lin[^]*People\n5/;
  expect(inbox()).toMatch(all);
  await app.press("label:Undo");
  expect(inbox()).not.toContain("Priority");
  // It may be a machine as well.
  await unfold(app);
  await app.press(row(statement()));
  await app.keyboard.press("mod+k");
  await app.type("label:Commands", "vip");
  await app.keyboard.press("enter");
  expect(inbox()).toMatch(/Priority\n1[^]*statement is ready[^]*Pinned/);
  await app.keyboard.press("mod+,");
  await app.press("role:tab[Senders]");
  await app.press("label:/^Remove, /");
  expect(engine.senders("priority")).toEqual([]);
});

test("whoever has blocked many finds one of them by a name or an address", async () => {
  const app = await start();
  await app.keyboard.press("mod+,");
  await app.press("role:tab[Senders]");
  const find = "label:Find a name or address";
  expect([app.shows(find), app.shows("text:/^Nobody yet/")]).toEqual([false, true]);
  const letters = engine.threads({ view: "done", account: null, limit: 100 });
  for (const address of new Set(letters.map(({ address }) => address))) engine.block(address);
  engine.block("@parcelpost.example");
  await app.waitFor(find);
  await app.type(find, "LESLIE");
  await app.press("label:Unblock, Leslie Grant");
  expect([app.shows("text:Nobody here by that name."), app.shows("label:/^Unblock, /")]).toEqual([true, false]);
  // Whoever writes from a company that is blocked as a whole is blocked too.
  await app.clear(find);
  await app.type(find, "noreply@parcelpost.example");
  expect(app.shows("label:Unblock, Everyone at parcelpost.example")).toBe(true);
  expect(app.shows("label:Unblock, Peter Novak")).toBe(false);
});
