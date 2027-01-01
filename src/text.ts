// How the app writes times, names and sizes.
import { locale, localeSettings, network, platform } from "nsh";
import { t } from "nsh/i18n";
import type { Kind, Message, Person, Problem, Thread } from "./native";

const DAY = 86_400_000;

/** Whether the app speaks Chinese, which sets names and sentences side by side in its own way. */
export const chinese = () => t("tongue") === "zh";

/**
 * How the user's region writes dates and lists, if it speaks as the app does. The formats of a system can be in another
 * language than its words, and "Yesterday" does not go with "12月29日".
 */
export const written = () => (locale().startsWith(t("tongue")) ? locale() : t("tongue"));

const midnight = (at: number) => new Date(at).setHours(0, 0, 0, 0);

/** Whole days from the day of `at` to today; negative for days to come. */
export const daysAgo = (at: number) => Math.round((midnight(Date.now()) - midnight(at)) / DAY);

export const write = (at: number, options: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat(written(), options).format(new Date(at));

/** The time, with 24 or 12 hours as the system has it. */
export const clock = (at: number) =>
  write(at, { hour: "numeric", minute: "2-digit", hourCycle: localeSettings().hourCycle });

/** The day, as short as it can be told apart from others. Inside a sentence, tomorrow has no capital. */
export function day(at: number, inside = false) {
  const ago = daysAgo(at);
  if (inside && Math.abs(ago) < 2)
    return new Intl.RelativeTimeFormat(written(), { numeric: "auto" }).format(-ago, "day");
  if (ago === 0) return t("time.today");
  if (ago === 1) return t("time.yesterday");
  if (ago === -1) return t("time.tomorrow");
  return Math.abs(ago) < 7 ? write(at, { weekday: "long" }) : date(at);
}

/** That by its date, which can be told apart without its year for most of one. */
export const date = (at: number) =>
  write(at, { year: Math.abs(daysAgo(at)) < 300 ? undefined : "numeric", month: "short", day: "numeric" });

export const month = (at: number) => write(at, { month: "long", year: "numeric" });

export const year = (at: number) => write(at, { year: "numeric" });

/** When something happened, for a list: the time today, the day before that. */
export const when = (at: number) => (daysAgo(at) === 0 ? clock(at) : day(at));

/** A day with the time. A date that ends in a number does not run into it. */
export const timed = (day: string, at: number) => `${day}${/\d$/.test(day) ? "," : ""} ${clock(at)}`;

/** When something happened, for the page of it: always with the time. */
export const moment = (at: number, inside?: boolean) => timed(day(at, inside), at);

export const fullDay = (at: number) => write(at, { year: "numeric", month: "long", day: "numeric" });

export const fullDate = (at: number) =>
  write(at, { weekday: "long", year: "numeric", month: "long", day: "numeric", hour: "numeric", minute: "2-digit" });

export function ago(at: number) {
  const minutes = Math.round((Date.now() - at) / 60_000);
  const format = new Intl.RelativeTimeFormat(written(), { numeric: "auto", style: "short" });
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

/** How many there are, where there is little room to say so. */
export const many = (count: number) => (count > 99 ? "99+" : `${count}`);

/** A file as it is read out. */
export const fileLabel = (file: { name: string; size: number | null }) =>
  aloud(file.name, file.size && size(file.size));

/** A name in a sentence, between the marks Unicode has for one that may be written in another direction. */
export const marked = (name: string) => `\u2068${name}\u2069`;

/** A sentence with names in it: Chinese puts a space next to Latin words, but none between its own. */
export const spaced = (text: string) =>
  text.replace(/(?<=[\p{Script=Han}”]\u2069?) (?=\u2068?[\p{Script=Han}“])/gu, "");

export const domainOf = (address: string) => address.slice(address.lastIndexOf("@") + 1);

/** Whether an address stands for everybody at a domain, as "@example.com" does. */
export const isEverybody = (address: string) => address.startsWith("@");

export const nameOf = ({ name, address }: Person) =>
  name || (isEverybody(address) ? t("who.everybody", { domain: domainOf(address) }) : address);

/** Whether somebody is behind a letter, for them to have a stamp on it: they wrote it, or ask the user to a meeting. */
export const human = (kind: Kind) => kind === "person" || kind === "invitation";

/** Whoever sent a letter. A machine without a name is known by its domain, for `no-reply` says nothing. */
export const senderOf = ({ from, kind }: Message) => from.name || (human(kind) ? from.address : domainOf(from.address));

/** A Lihua server as the user knows it: by its name, not by its whole address. */
export const hostOf = (server: string) => new URL(server).host;

/** What somebody is called among several. "The", "Dr." and "J." are no first names. */
const given = (name: string) => (/^(?!The )[\p{Script=Latin}'’-]+ /u.test(name) ? name.split(" ")[0] : name);

/** Who a thread is with, or whom it went to: "Tom Whitfield", "Tom, Leslie", "Tom, Leslie, Peter +2". */
export const others = ({ recipients, senders }: Thread) =>
  people(recipients.length ? recipients : senders.filter((name) => name));

/** Who else than the user wrote last in a thread, if anybody did. */
export const writer = ({ senders }: Thread) => senders.findLast((name) => name);

/** Whose stamp or mark a thread carries, and whose name stands on it. */
export const face = (thread: Thread) => writer(thread) ?? thread.recipients[0] ?? thread.address;

/** What is read out about something, one after the other. */
export const aloud = (...parts: (string | number | false | null | undefined)[]) =>
  parts.filter(Boolean).join(chinese() ? "，" : ", ");

/** Words that stay in one line together: Chinese ones could be parted between any two characters. */
export const unbroken = (text: string) =>
  text.replaceAll(" ", "\u00a0").replace(/(?<=[\p{Script=Han}，])(?=\S)|(?<=\S)(?=\p{Script=Han})/gu, "\u2060");

/** What was typed, without the thin spaces that the iPhone's Pinyin has between syllables until a word is chosen. */
export const asTyped = (text: string) => text.replaceAll("\u2006", "");

/** Names or addresses, one after the other. */
export const listed = (names: string[]) => names.join(chinese() ? "、" : ", ");

/** Several names in a sentence, or things that were done: "one, two, and three". */
export const and = (names: string[]) => new Intl.ListFormat(written()).format(names);

/** To whom something goes. */
export const to = (names: string) => spaced(t("to", { names }));

/** The same among letters that came, where one nobody answered yet stands out. */
export const senders = (thread: Thread) => (thread.recipients.length ? to(others(thread)) : others(thread));

/** Several names in one line. */
export const people = (names: string[]) =>
  names.length === 1
    ? names[0]
    : listed(names.slice(0, 3).map(given)) + (names.length > 3 ? ` +${names.length - 3}` : "");

/** Assistants by the names people know. The engine has what they call themselves. */
const known: Record<string, string> = {
  "claude-code": "Claude Code",
  codex: "Codex",
  cursor: "Cursor",
  "gemini-cli": "Gemini CLI",
  antigravity: "Antigravity",
  opencode: "OpenCode",
  copilot: "Copilot",
};
export const assistant = (name: string | null) => known[name ?? ""] ?? name ?? "";

/** Whether something goes by what was typed. Latin words are found by how they begin: "in" is the inbox, not a pin. */
export const goesBy = (names: string[], typed: string) =>
  names.some((name) => ` ${name.toLowerCase()}`.includes(/^\w/.test(typed) ? ` ${typed}` : typed));

/** A number of one or two digits as dates and times have it. */
export const two = (n: number) => String(n).padStart(2, "0");

/** A code the way it is read out. */
export const grouped = (code: string) => code.replace(/^(\d{3})(\d{3})$/, "$1 $2");

/** The one letter that stands for a name. */
export const initial = (name: string) => (name.match(/[\p{L}\p{N}]/u)?.[0] ?? "·").toUpperCase();

/** What is on its way of a letter of which not everything is here. */
export const coming = ({ held }: Message) => t(held === "nothing" ? "rest.letter" : "rest.coming");

/** What went wrong with a server, as the user would say it. */
export function explain(problem: Problem) {
  if (problem.kind === "other") return problem.text;
  // On Linux it is a program of its own that keeps passwords, and not everybody has one.
  const kind = problem.kind === "keychain" && platform.os === "linux" ? "keychain.linux" : problem.kind;
  return t(`problem.${kind}`, { host: problem.host ?? "", said: problem.said ?? "" });
}

/** Whether it is only that there is no connection now. Lihua tries again by itself. */
export const offline = ({ kind }: Problem) =>
  kind === "offline" || kind === "unknown" || kind === "unreachable" || kind === "lost";

/** Whether signing in to the account again can end it. */
export const curable = ({ kind }: Problem) =>
  ["password", "expired", "noPassword", "noPasswords", "certificate", "insecure"].includes(kind);

/** The same for an account that has worked: no connection is nobody's mistake then, and the password was right once. */
export function trouble(problem: Problem) {
  if (offline(problem))
    return network().online ? t("status.offline", { host: problem.host ?? "" }) : t("status.unplugged");
  return problem.kind === "password" ? t("status.password") : explain(problem);
}
