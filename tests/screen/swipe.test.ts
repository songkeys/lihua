// Two fingers on a row, as a touchpad reports them.
import { expect, open, test } from "nsh/test";

const letter = "label:Letter";
/** What a push to the right does, a long one, and a long one to the left. */
const does = {
  macos: ["done", "read", "deleted"],
  // Nothing tells a long push from a flick there, so nothing more is done.
  windows: ["done", "done", "done"],
  // There the test can only turn a wheel, and that leaves a row where it is.
  linux: ["nothing", "nothing", "nothing"],
};

async function start() {
  const app = await open("./row.tsx", { width: 480, height: 240 });
  const did = () => app.texts("id:did")[0];
  /** To the right, or to the left. */
  const push = async (by: number) => {
    await app.scroll(letter, -by);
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
  const [near, far, left] = does[app.texts("id:os")[0] as keyof typeof does];
  expect(await push(160)).toBe(near);
  expect(await push(1200)).toBe(far);
  expect(await push(-1200)).toBe(left);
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
