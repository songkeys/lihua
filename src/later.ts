// "Not now": when mail comes back, or when a letter leaves.
import { type Signal, signal } from "nsh";
import { t } from "nsh/i18n";
import { following, inHand, later } from "./mail";

/** Who is asking for a time, and what happens with it. */
export type Asking = { title: string; note?: string; someday: boolean; done: (until: number | null) => void };
export const asking = signal<Asking | null>(null);

export function askLater(them = inHand()) {
  if (them.length) asking.set({ title: t("later.title"), someday: true, done: (until) => later(until, them) });
}

/** Asks in the window the letter is in. */
export function askSendTime(done: (at: number) => void, where: Signal<Asking | null> = asking) {
  const note = t(following() ? "later.send.note.server" : "later.send.note");
  where.set({ title: t("later.send"), note, someday: false, done: (at) => at && done(at) });
}

export type Time = { id: string; label: string; at: number };

/** The times people mean most often, from now on. */
export function choices(now = new Date()): Time[] {
  const at = (days: number, hour: number) =>
    new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, hour).getTime();
  const weekday = now.getDay();
  const out: Time[] = [];
  if (now.getHours() < 15) out.push({ id: "today", label: t("later.today"), at: at(0, now.getHours() + 3) });
  if (now.getHours() < 18) out.push({ id: "evening", label: t("later.evening"), at: at(0, 19) });
  out.push({ id: "tomorrow", label: t("later.tomorrow"), at: at(1, 9) });
  if (weekday >= 1 && weekday <= 4) out.push({ id: "weekend", label: t("later.weekend"), at: at(6 - weekday, 9) });
  out.push({ id: "week", label: t("later.week"), at: at((8 - weekday) % 7 || 7, 9) });
  return out;
}
