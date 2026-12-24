// How the app looks and speaks on this machine. What concerns the mail is in
// the engine's settings, where the command line sees it too.
import { setColorScheme, signal, Storage } from "nsh";
import { Application } from "nsh/desktop";
import { setLocale } from "nsh/i18n";
import { complain } from "../ui/Toast";

export type Appearance = "system" | "light" | "dark";
export type Language = "system" | "en" | "zh";

export const appearance = signal<Appearance>("system");
export const language = signal<Language>("system");

export function setAppearance(to: Appearance) {
  appearance.set(to);
  setColorScheme(to);
  void Storage.setItem("appearance", to);
}

export function setLanguage(to: Language) {
  language.set(to);
  setLocale(to === "system" ? null : to);
  void Storage.setItem("language", to);
}

/** Whether the system opens Lihua when the user logs in. The system keeps this, and has a setting for it too. */
export const atLogin = signal(false);
export const readAtLogin = async () => atLogin.set(await Application.launchAtLogin());

export const setAtLogin = (on: boolean) =>
  Application.setLaunchAtLogin(on)
    .catch((error: Error) => complain(error.message))
    .then(readAtLogin);

/** Puts back what the user chose, before anything shows. */
export async function loadPrefs() {
  const [look, tongue] = await Promise.all([Storage.getItem("appearance"), Storage.getItem("language")]);
  if (look) setAppearance(look as Appearance);
  if (tongue) setLanguage(tongue as Language);
}
