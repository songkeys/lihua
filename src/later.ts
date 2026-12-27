// "Not now": when mail comes back, or when a letter leaves.
import { cleanup, type Signal, signal, type ViewRef } from "nsh";
import { t } from "nsh/i18n";
import { following, inHand, later } from "./mail";
import type { Thread } from "./native";

/** What a time is asked for, what happens with it, and what the question hangs from. */
export type Asking = {
  title: string;
  note?: string;
  /** What the button says that takes a day and an hour. */
  take: (time: string) => string;
  by?: ViewRef;
  side: "top" | "right" | "bottom";
  done: (at: number) => void;
  /** Leaves it until somebody writes back, where that may happen. */
  wait?: () => void;
};
export const asking = signal<Asking | null>(null);

/** Where letters are on screen, by their ids, and the buttons that ask for a time, by the letters they are for. */
const places = new Map<string, ViewRef>();
/** Keeps such a place for as long as it is there. To be called in an effect. */
export function stand(name: string, view: ViewRef) {
  places.set(name, view);
  cleanup(() => places.get(name) === view && places.delete(name));
}
export const placeAt = (name: string) => places.get(name);
export const buttonFor = (them: Thread[]) => `button ${them.map(({ id }) => id).join()}`;

/** For the letters in hand that is their button, if there is one, and for all others the row in the list. */
function placeOf(them: Thread[]) {
  const button = buttonFor(them);
  return button === buttonFor(inHand()) && places.has(button) ? button : them[0]?.id;
}

/** Asks next to the letters it is about. */
export function askLater(them = inHand(), at = placeOf(them)) {
  if (!them.length) return;
  asking.set({
    title: t("later.title"),
    note: t("later.note"),
    take: (time) => t("later.take", { time }),
    by: places.get(at),
    side: at === buttonFor(them) ? "bottom" : "right",
    done: (until) => later(until, them),
    // Machines do not write back, and nobody else does before they were written to.
    wait: them.every(({ kind, senders }) => kind === "person" && senders.at(-1) === "")
      ? () => later(null, them)
      : undefined,
  });
}

/** Asks in the window the letter is in. */
export function askSendTime(done: (at: number) => void, by: ViewRef, where: Signal<Asking | null>) {
  const note = t(following() ? "later.send.note.server" : "later.send.note");
  where.set({ title: t("later.send"), note, take: (time) => t("later.send.take", { time }), by, side: "top", done });
}

export type Time = { id: "today" | "evening" | "morning" | "tomorrow" | "weekend" | "week"; label: string; at: number };

/** The times people mean most often, from now on. */
export function choices(now = new Date()): Time[] {
  const at = (days: number, hour: number) =>
    new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, hour).getTime();
  const [hour, weekday] = [now.getHours(), now.getDay()];
  const out: Time[] = [];
  // Whoever is still up at night thinks of the time after they have slept.
  if (hour < 6) out.push({ id: "morning", label: t("later.morning"), at: at(0, 9) });
  else if (hour < 15) out.push({ id: "today", label: t("later.today"), at: at(0, hour + 3) });
  if (hour < 18) out.push({ id: "evening", label: t("later.evening"), at: at(0, 19) });
  out.push({ id: "tomorrow", label: t("later.tomorrow"), at: at(1, 9) });
  if (weekday >= 1 && weekday <= 4) out.push({ id: "weekend", label: t("later.weekend"), at: at(6 - weekday, 9) });
  // On a Sunday that is tomorrow.
  if (weekday) out.push({ id: "week", label: t("later.week"), at: at(8 - weekday, 9) });
  return out;
}
