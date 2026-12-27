import { expect, test } from "nsh/test";
import { sides } from "../components/pushes";
import type { Place, Thread } from "../src/native";
import { swipes } from "../src/prefs";

/** What a push does to a letter there: a little to the right, further on, and the same to the left. */
function done(place: Place) {
  const { right, left } = sides({ id: "1", accountId: "1", place, unread: true, pinned: false } as Thread);
  return [right.near, right.far, left.near, left.far].map((act) => act?.name ?? null);
}

test("a push does what the user chose, where that makes sense for the letter", () => {
  expect(done("inbox")).toEqual(["Done", "Read", "Pin", "Delete"]);

  swipes.right[1]("later");
  swipes["right.far"][1]("none");
  swipes.left[1]("trash");
  swipes["left.far"][1]("spam");
  expect(done("inbox")).toEqual(["Later", null, "Delete", "Spam"]);
  // What is done is not put off, and nothing is thrown away twice.
  expect(done("done")).toEqual([null, null, "Delete", "Spam"]);
  expect(done("trash")).toEqual([null, null, null, "Spam"]);
  // Whoever writes for the first time is accepted or blocked, whatever was chosen.
  expect(done("screener")).toEqual(["Accept", null, null, "Block"]);
});
