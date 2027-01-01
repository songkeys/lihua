// "Not now": when mail comes back, or when a letter leaves.
import { cleanup, type ViewRef } from "nsh";
import { t } from "nsh/i18n";
import { panelFor } from "../ui/Panel";
import { column } from "./desk";
import { awaits, filed, following, inHand, later } from "./mail";
import type { Thread } from "./native";

/** What a time is asked for, what happens with it, and what the question hangs from in which window. */
export type Asking = {
  window: string;
  title: string;
  note?: string;
  /** What the button says that takes a day and an hour. */
  take: (time: string) => string;
  by?: ViewRef;
  side: "top" | "right" | "bottom" | "left";
  done: (at: number) => void;
  /** Leaves it until somebody writes back, where that may happen. */
  wait?: () => void;
};
export const asking = panelFor<Asking>();

/** Where letters are in a window, by their ids, and the buttons that ask for a time, by the letters they are for. */
const places = new Map<string, ViewRef>();
const nameIn = (window: string, name: string) => `${window} ${name}`;
/** Keeps such a place for as long as it is there. To be called in an effect. */
export function stand(name: string, view: ViewRef, window = "main") {
  const key = nameIn(window, name);
  places.set(key, view);
  cleanup(() => places.get(key) === view && places.delete(key));
}
export const placeAt = (name: string, window = "main") => places.get(nameIn(window, name));
/** At which side of a button over or under a letter such a question is: beside a dock that stands on end. */
export const sideOf = () => (column() ? "left" : "bottom");
export const buttonFor = (them: Thread[]) => `button ${them.map(({ id }) => id).join()}`;
/** The button with all that can be done with a letter. */
export const MORE = "more";

/**
 * For the letters in hand that is their button, if there is one, and for all others the row in the list. In the window
 * that a letter has to itself there always is one with the rest.
 */
function placeOf(them: Thread[], window: string) {
  const button = buttonFor(them);
  if (window !== "main") return placeAt(button, window) ? button : MORE;
  return button === buttonFor(inHand()) && placeAt(button) ? button : them[0].id;
}

/** What putting letters off is called. Where an answer is still to come, that is a reminder of it. */
export const laterName = (them: Thread[]) => (them.length && them.every(awaits) ? "act.remind" : "act.later");

const question = (awaited: boolean) => ({
  title: t(awaited ? "remind.title" : "later.title"),
  note: t(awaited ? "remind.note" : "later.note"),
  take: (time: string) => t("later.take", { time }),
});

/** Asks next to the letters it is about. */
export function askLater(them = inHand(), at?: string, window = "main") {
  if (!them.length) return;
  at ??= placeOf(them, window);
  const awaited = them.every(awaits);
  asking.set({
    ...question(awaited),
    window,
    by: placeAt(at, window),
    side: at === them[0].id ? "right" : sideOf(),
    done: (until) => later(until, them),
    // What is out of the way comes back by itself when they answer.
    wait: awaited && !them.every(filed) ? () => later(null, them) : undefined,
  });
}

/** Asks when to remind the user of a letter they write. */
export const askReminder = (done: (at: number) => void, by: ViewRef, window: string) =>
  asking.set({ ...question(true), window, by, side: "top", done });

/** Asks when one is to leave. */
export function askSendTime(done: (at: number) => void, by: ViewRef, window: string) {
  const note = t(following() ? "later.send.note.server" : "later.send.note");
  const take = (time: string) => t("later.send.take", { time });
  asking.set({ title: t("later.send"), note, take, window, by, side: "top", done });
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
