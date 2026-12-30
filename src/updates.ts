// New versions of Lihua. It finds them where its source is, gets them by itself, and changes over when the user quits.
import { effect, openUrl, signal } from "nsh";
import { Application } from "nsh/desktop";
import { t } from "nsh/i18n";
import { checkForUpdate, downloadUpdate, installOnQuit, shellInfo } from "nsh/updater";
import { touch } from "../ui/touch";
import { leave } from "./letters";
import { updatesItself } from "./prefs";
import { openSettings } from "./windows";

export const SOURCE = "https://github.com/songkeys/lihua";
const HOUR = 3_600_000;

/** The version that runs. There is none, and nothing newer either, where the app was started from its source. */
export const version = shellInfo().version;
/** Whether it gets newer ones by itself. On a phone they come from where the app came from. */
export const renews = !touch && Boolean(version);

type Step =
  | { is: "idle" | "looking" | "latest" | "unreachable" }
  /** A newer one is on its way, waits for the app to quit, or has to be got by hand. */
  | { is: "coming" | "ready" | "out"; version: string };

/** What came of looking for a newer version. */
export const step = signal<Step>({ is: "idle" });
/** How much of the one that is on its way is here. */
export const percent = signal(0);

/** A newer version that the user can do something about. */
export function newer() {
  const now = step();
  return now.is === "ready" || now.is === "out" ? now : null;
}

/** Looks for a newer version, and gets it. That there is no way to do so is only said to somebody who `asked`. */
export async function look(asked = false) {
  // One that is ready takes over first, and then looks for the next.
  if (["looking", "coming", "ready"].includes(step().is)) return;
  step.set({ is: "looking" });
  const found = await checkForUpdate().catch(() => undefined);
  if (!found) return step.set({ is: found === null ? "latest" : asked ? "unreachable" : "idle" });
  const { version } = found;
  if (!found.canInstall) return step.set({ is: "out", version });
  percent.set(0);
  step.set({ is: "coming", version });
  try {
    await downloadUpdate(({ received, total }) => total && percent.set(Math.floor((100 * received) / total)));
    await installOnQuit();
    step.set({ is: "ready", version });
  } catch {
    // What stopped it here need not stop the user.
    step.set({ is: "out", version });
  }
}

/** Looks from time to time, as long as the user wants that. */
export const keepUp = () =>
  effect(() => {
    if (!renews || !updatesItself()) return;
    // Not while the app still starts.
    const first = setTimeout(() => void look(), 20_000);
    const later = setInterval(() => void look(), 4 * HOUR);
    return () => {
      clearTimeout(first);
      clearInterval(later);
    };
  });

/** Quits as the user would, and starts again as the new version. */
export const restart = () => void leave().finally(() => Application.restart());

/** What is new in a version, and where one gets it by hand. */
export const showRelease = (version: string) => void openUrl(`${SOURCE}/releases/tag/v${version}`);

/** What there is to do about it, for the menu bar and the palette. */
export const offer = () =>
  step().is === "ready"
    ? { label: t("update.restart"), run: restart }
    : {
        label: t("update.check"),
        run: () => {
          openSettings();
          void look(true);
        },
      };
