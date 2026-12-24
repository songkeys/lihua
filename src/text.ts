// How the app writes times, names and sizes.
import { locale } from "nsh";
import { t } from "nsh/i18n";
import type { Message, Person, Problem, Thread } from "./native";

const DAY = 86_400_000;

const midnight = (at: number) => new Date(at).setHours(0, 0, 0, 0);

/** Whole days from the day of `at` to today; negative for days to come. */
export const daysAgo = (at: number) => Math.round((midnight(Date.now()) - midnight(at)) / DAY);

const write = (at: number, options: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat(locale(), options).format(new Date(at));

export const clock = (at: number) => write(at, { hour: "numeric", minute: "2-digit" });

/** The day, as short as it can be told apart from others. Inside a sentence, tomorrow has no capital. */
export function day(at: number, inside = false) {
  const ago = daysAgo(at);
  if (inside && Math.abs(ago) < 2)
    return new Intl.RelativeTimeFormat(locale(), { numeric: "auto" }).format(-ago, "day");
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
export const moment = (at: number, inside?: boolean) => `${day(at, inside)} ${clock(at)}`;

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

/** When a device or an agent last came to the server, which writes that down no closer than an hour. */
export function lastUsed(at: number | null) {
  if (at === null) return t("devices.unused");
  return Date.now() - at < 3_600_000 ? t("devices.recent") : t("devices.used", { ago: ago(at) });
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

/** A file as it is read out. */
export const fileLabel = (file: { name: string; size: number | null }) =>
  file.size ? `${file.name}, ${size(file.size)}` : file.name;

/** A sentence with a name in it: Chinese puts a space next to Latin words, but none between its own. */
export const spaced = (text: string) => text.replace(/(?<=\p{Script=Han}) (?=\p{Script=Han})/gu, "");

export const nameOf = (person: Person) => person.name || person.address;

/** A Lihua server as the user knows it: by its name, not by its whole address. */
export const hostOf = (server: string) => new URL(server).host;

const given = (name: string) => (/^[\p{Script=Latin}'’.-]+ /u.test(name) ? name.split(" ")[0] : name);

/** Who a thread is with: "Tom Whitfield", "Tom, Leslie", "Tom, Leslie, Peter +2". */
export function senders(thread: Thread) {
  const others = thread.senders.filter((name) => name);
  if (!others.length) return spaced(t("to", { names: people(thread.recipients) }));
  return people(others);
}

const people = (names: string[]) =>
  names.length === 1
    ? names[0]
    : names.slice(0, 3).map(given).join(", ") + (names.length > 3 ? ` +${names.length - 3}` : "");

/** The one letter that stands for a name. */
export const initial = (name: string) => (name.match(/[\p{L}\p{N}]/u)?.[0] ?? "·").toUpperCase();

/** What is on its way of a letter of which not everything is here. */
export const coming = ({ held }: Message) => t(held === "nothing" ? "rest.letter" : "rest.coming");

/** What went wrong with a server, as the user would say it. */
export const explain = (problem: Problem) =>
  problem.kind === "other"
    ? problem.text
    : t(`problem.${problem.kind}`, { host: problem.host ?? "", said: problem.said ?? "" });

/** Whether it is only that there is no connection now. Lihua tries again by itself. */
export const offline = ({ kind }: Problem) => kind === "unknown" || kind === "unreachable" || kind === "lost";

/** The same for an account that has worked: its settings are right, so no connection is nobody's mistake. */
export const trouble = (problem: Problem) =>
  offline(problem) ? t("status.offline", { host: problem.host ?? "" }) : explain(problem);
