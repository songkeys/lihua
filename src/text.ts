// How the app writes times, names and sizes.
import { locale } from "nsh";
import { t } from "nsh/i18n";
import type { Person, Thread } from "./native";

const DAY = 86_400_000;

const midnight = (at: number) => new Date(at).setHours(0, 0, 0, 0);

/** Whole days from the day of `at` to today; negative for days to come. */
export const daysAgo = (at: number) => Math.round((midnight(Date.now()) - midnight(at)) / DAY);

const write = (at: number, options: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat(locale(), options).format(new Date(at));

export const clock = (at: number) => write(at, { hour: "numeric", minute: "2-digit" });

/** The day, as short as it can be told apart from others. */
export function day(at: number) {
  const ago = daysAgo(at);
  if (ago === 0) return t("time.today");
  if (ago === 1) return t("time.yesterday");
  if (ago === -1) return t("time.tomorrow");
  if (Math.abs(ago) < 7) return write(at, { weekday: "long" });
  // A day of the year is told apart without its year for most of one.
  const year = Math.abs(ago) < 300 ? undefined : "numeric";
  return write(at, { year, month: "short", day: "numeric" });
}

export const month = (at: number) => write(at, { month: "long", year: "numeric" });

/** When something happened, for a list: the time today, the day before that. */
export const when = (at: number) => (daysAgo(at) === 0 ? clock(at) : day(at));

/** When something happened, for the page of it: always with the time. */
export const moment = (at: number) => `${day(at)} ${clock(at)}`;

export const fullDay = (at: number) => write(at, { year: "numeric", month: "long", day: "numeric" });

export const fullDate = (at: number) =>
  write(at, { weekday: "long", year: "numeric", month: "long", day: "numeric", hour: "numeric", minute: "2-digit" });

export function ago(at: number) {
  const minutes = Math.round((Date.now() - at) / 60_000);
  const format = new Intl.RelativeTimeFormat(locale(), { numeric: "auto", style: "short" });
  if (minutes < 1) return t("time.now");
  if (minutes < 60) return format.format(-minutes, "minute");
  if (minutes < 60 * 24) return format.format(-Math.round(minutes / 60), "hour");
  return format.format(-Math.round(minutes / 60 / 24), "day");
}

export function size(bytes: number) {
  const units = ["B", "KB", "MB", "GB"];
  let step = 0;
  while (bytes >= 1000 && step < units.length - 1) {
    bytes /= 1000;
    step++;
  }
  return `${bytes < 10 && step > 1 ? bytes.toFixed(1) : Math.round(bytes)} ${units[step]}`;
}

export const nameOf = (person: Person) => person.name || person.address;

const given = (name: string) => (/^[\p{Script=Latin}'’.-]+ /u.test(name) ? name.split(" ")[0] : name);

/** Who a thread is with: "Tom Whitfield", "Tom, Leslie", "Tom, Leslie, Peter +2". */
export function senders(thread: Thread) {
  const others = thread.senders.filter((name) => name);
  if (!others.length) return t("to", { names: people(thread.recipients) });
  return people(others);
}

const people = (names: string[]) =>
  names.length === 1
    ? names[0]
    : names.slice(0, 3).map(given).join(", ") + (names.length > 3 ? ` +${names.length - 3}` : "");

/** The one letter that stands for a name. */
export const initial = (name: string) => (name.match(/[\p{L}\p{N}]/u)?.[0] ?? "·").toUpperCase();
