// "Not now": when mail comes back, or when a letter leaves.
import { signal } from "nsh";
import { t } from "nsh/i18n";
import { conversation, later } from "./mail";

/** Who is asking for a time, and what happens with it. */
export type Asking = { title: string; someday: boolean; done: (until: number | null) => void };
export const asking = signal<Asking | null>(null);

export function askLater(id = conversation()?.thread.id) {
  if (id) asking.set({ title: t("later.title"), someday: true, done: (until) => later(until, id) });
}

export function askSendTime(done: (at: number) => void) {
  asking.set({ title: t("later.send"), someday: false, done: (at) => at && done(at) });
}

export type Choice = { id: string; label: string; at: number | null };

/** The times people mean most often, from now on. */
export function choices(now = new Date()): Choice[] {
  const at = (days: number, hour: number) =>
    new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, hour).getTime();
  const weekday = now.getDay();
  const out: Choice[] = [];
  if (now.getHours() < 15) out.push({ id: "today", label: t("later.today"), at: at(0, now.getHours() + 3) });
  if (now.getHours() < 18) out.push({ id: "evening", label: t("later.evening"), at: at(0, 19) });
  out.push({ id: "tomorrow", label: t("later.tomorrow"), at: at(1, 9) });
  if (weekday >= 1 && weekday <= 4) out.push({ id: "weekend", label: t("later.weekend"), at: at(6 - weekday, 9) });
  out.push({ id: "week", label: t("later.week"), at: at((8 - weekday) % 7 || 7, 9) });
  return out;
}
