// Lihua goes on getting mail once its window is closed. A Mac keeps such an app in the Dock. On Windows and Linux its
// icon in the tray brings the window back.
import { effect, Notifications, platform } from "nsh";
import { Application, Tray } from "nsh/desktop";
import { t } from "nsh/i18n";
import icon from "../assets/tray.png";
import { compose, leave } from "./letters";
import { closing, mailbox } from "./mail";
import { heardOfTray, inTray, setHeardOfTray } from "./prefs";
import { showMain } from "./windows";

export const hasTray = platform.desktop && platform.os !== "macos";

export const quit = () => void leave().finally(() => Application.quit());

export function tray() {
  if (!hasTray) return;
  /** Without mail of the user's own there is nothing to stay for. */
  const stays = () => inTray() && mailbox() === "own";
  effect(() => {
    if (!stays()) return Tray.set(null);
    Tray.set({
      icon,
      onClick: showMain,
      menu: [
        { label: t("tray.open"), onSelect: showMain },
        { label: t("menu.compose"), disabled: closing(), onSelect: () => compose() },
        { type: "separator" },
        { label: t("tray.quit"), onSelect: quit },
      ],
    });
  });
  // By itself the system would quit at once, with letters that are still about to leave.
  Application.setQuitMode("explicit");
  Application.on("lastWindowClosed", () => {
    if (!stays()) return quit();
    if (heardOfTray()) return;
    setHeardOfTray(true);
    void Notifications.show({ id: "tray", title: t("tray.stays"), body: t("settings.tray.note") });
  });
}
