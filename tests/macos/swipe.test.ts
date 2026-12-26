// Two fingers on a row, as a touchpad reports them. The headless runner knows no room beside what scrolls, so this one is
// for a Mac:
//   nsh test tests/macos/*.test.ts --target macos --headless
import { expect, open, test } from "nsh/test";

const letter = "label:Letter";

async function start() {
  const app = await open("./row.tsx", { width: 480, height: 240 });
  const did = () => app.texts("id:did")[0];
  /** To the right, or to the left. The fingers of a test go 20 points a frame, and the first few do not move it yet. */
  const push = async (by: number) => {
    await app.scroll("id:fingers", -by);
    await app.wait(1000);
    return did();
  };
  return { app, did, push };
}

test("a row is pushed a little way for one thing and further for another, and can be pressed afterwards", async () => {
  const { app, did, push } = await start();
  expect(await push(60)).toBe("nothing");
  // What throws something away takes the long way.
  expect(await push(-160)).toBe("nothing");
  expect(await push(160)).toBe("done");
  expect(await push(1200)).toBe("read");
  expect(await push(-1200)).toBe("deleted");
  await app.press(letter);
  expect(did()).toBe("opened");
});

test("keys leave a row where it is", async () => {
  const { app } = await start();
  const place = () => app.layout(letter)?.x;
  const at = place();
  await app.keyboard.press("Tab");
  for (const key of ["PageDown", "ArrowRight", "End"]) {
    await app.keyboard.press(key);
    await app.wait(500);
    expect(place()).toBe(at);
  }
});
