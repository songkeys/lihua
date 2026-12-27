// What the app says of a meeting that a letter is about.
import { locale } from "nsh";
import { t } from "nsh/i18n";
import { isUser } from "./mail";
import type { Attachment, Meeting, Message } from "./native";
import { aloud, clock, date, day, daysAgo, listed, timed } from "./text";

const DAY = 86_400_000;

/** The midnight here of a day that is given as midnight in UTC. */
function here(at: number) {
  const date = new Date(at);
  return new Date(date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate()).getTime();
}

/** When it takes place next, or did last. For one that takes whole days that is the first and the last of them. */
export function next({ start, end, allDay, repeats }: Meeting) {
  const from = repeats?.dates[0] ?? start;
  const to = from + end - start;
  return allDay ? { from: here(from), to: here(Math.max(from, to - 1)) } : { from, to };
}

const over = (meeting: Meeting) => next(meeting).to + (meeting.allDay ? DAY : 0) < Date.now();

/** Whether it is for the user to say if they come. */
export const asks = (meeting: Meeting | null): meeting is Meeting =>
  meeting?.method === "request" && !isUser(meeting.organizer.address) && !over(meeting);

/** Whether a letter only tells somebody if the user comes. That shows where they were asked. */
export const isAnswer = ({ outgoing, meeting }: Message) => outgoing && meeting?.method === "reply";

/** The day of a meeting. “Friday” is one to come, so last Friday goes by its date. */
const on = (at: number) => (daysAgo(at) > 1 ? date(at) : day(at));

/** When that is, in words: with its end, or `short`. */
export function time(meeting: Meeting, short = false) {
  const { from, to } = next(meeting);
  const same = daysAgo(from) === daysAgo(to);
  if (meeting.allDay) return same ? on(from) : `${on(from)} – ${on(to)}`;
  const end = same ? clock(to) : timed(on(to), to);
  return timed(on(from), from) + (short || from === to ? "" : ` – ${end}`);
}

/** The day it begins on, which is enough to tell one that was called off. */
export const dayOf = (meeting: Meeting) => on(next(meeting).from);

const weekday = (at: number) =>
  new Intl.DateTimeFormat(locale(), { weekday: locale().startsWith("zh") ? "short" : "long" }).format(at);

/** How often it takes place, if it does more than once. */
export function often({ repeats, allDay }: Meeting) {
  if (!repeats) return null;
  const { every, interval: count, until } = repeats;
  const at = (date: number) => (allDay ? here(date) : date);
  // On which days of the week it is, from Monday on.
  const week = repeats.dates.filter((date) => date - repeats.dates[0] < count * 7 * DAY).map(at);
  const found = new Map(week.map((date) => [(new Date(date).getDay() + 6) % 7, weekday(date)]));
  const days = listed([...found].sort(([a], [b]) => a - b).map(([, name]) => name));
  const working = [0, 1, 2, 3, 4].every((one) => found.has(one)) && found.size === 5;
  const always = {
    day: t("meeting.day"),
    week: working ? t("meeting.workdays") : t("meeting.week", { days }),
    month: t("meeting.month"),
    year: t("meeting.year"),
  };
  const sometimes = {
    day: t("meeting.days", { count }),
    week: t("meeting.weeks", { count, days }),
    month: t("meeting.months", { count }),
    year: t("meeting.years", { count }),
  };
  const often = (count > 1 ? sometimes : always)[every];
  return until ? t("meeting.until", { often, day: day(at(until), true) }) : often;
}

/** What whoever sent a letter does with it, said after their name. */
export function deed(message: Message, messages: Message[]) {
  const { method, answer } = message.meeting!;
  if (method === "cancel") return t("meeting.cancels");
  if (method === "reply") return t(`meeting.comes.${answer ?? "accepted"}`);
  return t(before(message, messages) ? "meeting.moves" : "meeting.asks");
}

/** What a letter about a meeting comes to, said after the name of whoever sent it. */
export const inShort = (message: Message, messages: Message[]) =>
  aloud(deed(message, messages), message.meeting!.method === "request" && time(message.meeting!, true));

/**
 * What a letter that came before this one said of the same meeting. For one of a series that may have been a letter about
 * all of them, and then it is what that said of this one.
 */
export function before({ id, meeting }: Message, messages: Message[]) {
  const { uid, one } = meeting!;
  const earlier = messages.slice(
    0,
    messages.findIndex((message) => message.id === id),
  );
  const was = earlier.findLast(
    ({ meeting: it }) => it?.method === "request" && it.uid === uid && [one, null].includes(it.one),
  )?.meeting;
  if (!was || one === null || was.one !== null) return was;
  return { ...was, start: one, end: one + was.end - was.start, repeats: null };
}

/** The file that a calendar reads it from. */
export const isCalendar = ({ mime }: Attachment) => mime === "text/calendar" || mime === "application/ics";
