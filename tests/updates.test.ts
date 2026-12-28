// New versions of the app. A run from its source gets none, so what brings them is played here.
import { expect, test } from "nsh/test";
import { patience, start } from "./start";

/** The app as it was downloaded, with what is newer than it, and what was done about that. */
async function installed(newer: { version: string; canInstall: boolean } | null) {
  const did: string[] = [];
  const doing = (what: string) => async () => void did.push(what);
  const app = await start(undefined, undefined, {
    "nsh/updater": {
      shellInfo: { version: "0.1.0" },
      checkForUpdate: async () => (did.push("look"), newer),
      downloadUpdate: doing("download"),
      installOnQuit: doing("install"),
    },
    "nsh/desktop": { "Application.restart": doing("restart") },
  });
  return { app, did };
}

test("a new version comes by itself, and takes over when the user wants it to", async () => {
  const { app, did } = await installed({ version: "0.2.0", canInstall: true });
  await app.clock!.fastForward(30_000);
  await app.waitFor("label:Settings, Lihua 0.2.0 is ready", patience);
  expect(did).toEqual(["look", "download", "install"]);
  // It waits, and is not looked for again.
  await app.clock!.fastForward(5 * 3_600_000);
  expect(did.length).toBe(3);
  await app.press("label:Settings, Lihua 0.2.0 is ready");
  await app.press("Restart to Update");
  await app.waitUntil(() => did.includes("restart"), patience);
});

test("one that cannot be put in is got by hand", async () => {
  const { app } = await installed({ version: "0.2.0", canInstall: false });
  await app.clock!.fastForward(30_000);
  await app.press("label:Settings, Lihua 0.2.0 is out");
  await app.press("Download");
  expect(app.openedUrls()).toEqual(["https://github.com/songkeys/lihua/releases/tag/v0.2.0"]);
});

test("whoever wants no new versions is not looked for any, unless they ask", async () => {
  const { app, did } = await installed(null);
  await app.keyboard.press("mod+,");
  await app.press("Update automatically");
  await app.clock!.fastForward(5 * 3_600_000);
  expect(did).toEqual([]);
  await app.press("Check for Updates");
  await app.waitFor("text:Lihua 0.1.0 is the latest", patience);
  expect(did).toEqual(["look"]);
});
