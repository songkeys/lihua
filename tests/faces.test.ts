import { expect, test } from "nsh/test";
import { onStamp, pictureOf, spoiled } from "../src/faces";
import { accounts, mailbox } from "../src/mail";
import { type Account, engine } from "../src/native";

test("pictures are looked for a few at a time, and are there for whoever is shown", async () => {
  const asked: string[] = [];
  const answers: ((picture: string | null) => void)[] = [];
  engine.face = () => ({ picture: null, due: true });
  engine.findFace = (address) => (asked.push(address), new Promise((answer) => answers.push(answer)));
  mailbox.set("own");

  const people = Array.from({ length: 100 }, (_, i) => `${i}@pens.example`);
  for (let twice = 0; twice < 2; twice++) for (const one of people) expect(pictureOf(one)).toBe(null);
  expect(asked).toEqual(people.slice(0, 4));
  answers[1]("data:image/png;base64,");
  await new Promise((done) => setTimeout(done));
  expect(people.map((one) => pictureOf(one) !== null).indexOf(true)).toBe(1);
  // Whoever is on the screen now, and not whoever has been scrolled past.
  expect(asked.slice(4)).toEqual(["99@pens.example"]);
});

test("a stamp has a photo on it, or the logo of a company that is not the user's own", () => {
  engine.face = (address, company) => ({
    picture: company ? "logo" : address.startsWith("mei") ? "photo" : null,
    due: false,
  });
  accounts.set([{ email: "hua@letters.example", aliases: ["hua@desk.example"] } as Account]);
  mailbox.set("own");

  expect(onStamp("mei@pens.example")).toEqual({ photo: "photo" });
  expect(onStamp("ann@pens.example")).toEqual({ logo: "logo" });
  expect(onStamp("ann@desk.example")).toBe(null);
  spoiled("ann@pens.example");
  expect(onStamp("ann@pens.example")).toBe(null);
});
