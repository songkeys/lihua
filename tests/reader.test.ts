import { expect, test } from "nsh/test";
import { engine } from "../src/native";
import { fetchRest, passBy } from "../src/reader";

test("letters that are looked at together come together, and what was passed by does not", async () => {
  const asked: string[][] = [];
  engine.download = async (ids) => (asked.push(ids), null);
  const [, ...looked] = ["a", "b", "c"].map(fetchRest);
  passBy("a");
  await Promise.all(looked);
  expect(asked).toEqual([["b", "c"]]);

  engine.download = () => Promise.reject(new Error("gone"));
  const said = await Promise.all(["d", "e"].map((id) => fetchRest(id).catch((error: Error) => error.message)));
  expect(said).toEqual(["gone", "gone"]);
});
