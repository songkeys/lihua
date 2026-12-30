// What a search can be narrowed to: who wrote, what came with it, where it lies, and when that was. Each is an operator
// that the engine reads, such as `from:mei`, and may as well be typed as that.
import { computed } from "nsh";
import { t } from "nsh/i18n";
import type { IconName } from "../ui/icons";
import { engine, type Person } from "./native";
import { searches, setSearches } from "./prefs";
import { goesBy, month, nameOf, spaced, two, year } from "./text";

/** Whether somebody wrote a letter, or it went to them, or either. */
export type By = "from" | "to" | "with";
export type Filter = {
  /** As the engine reads it. */
  text: string;
  /** As the user does. */
  label: string;
  /** Whom it is about. Everybody at a company goes by its domain. */
  who?: Person & { by: By };
};
/** What is looked for: words, and what narrows them down. */
export type Search = { words: string; filters: Filter[] };
/** What somebody may mean, and what is looked for if they do. */
export type Offer = Search & {
  id: string;
  label: string;
  aside?: string;
  icon?: IconName;
  who?: Person;
  /** The address of a company, which has its logo. */
  company?: string;
  /** What takes it from anywhere. */
  shortcut?: string;
};

/** The operators there are to begin with. */
export const operators = ["from:", "to:", "with:", "subject:", "has:", "is:", "in:", "on:", "before:", "after:"];

/** The letters of somebody, or of everybody at a domain. */
export const lettersOf = ({ name, address }: Person, by: By = "from"): Filter => ({
  text: `${by}:${address}`,
  label: spaced(t(`search.${by}`, { name: name || address })),
  who: { name, address, by },
});

/** Only the letter that is open. That is looked through by the app itself, and nothing else goes with it. */
export const here = (): Filter => ({ text: "in:this", label: t("search.this") });
export const isHere = ({ text }: Filter) => text === "in:this";

/** Of these a letter has only one: when it is from, where it lies, and what it is. */
const single = [/^(on|newer_than):/, /^in:/, /^is:(person|invitation|notice|newsletter)$/];
const clash = (a: Filter, b: Filter) =>
  a.text === b.text || isHere(a) || isHere(b) || single.some((kind) => kind.test(a.text) && kind.test(b.text));
/** The filters with another one, which takes the place of what it cannot go with. */
export const narrowed = (filters: Filter[], by: Filter) => [...filters.filter((one) => !clash(one, by)), by];

/** A filter that goes by a name, and what else people call it. */
type Known = Filter & { icon: IconName; also?: string };

const inPlace = (
  name: "inbox" | "later" | "done" | "sent" | "spam" | "trash",
  icon: IconName,
  also: string,
): Known => ({
  text: `in:${name}`,
  label: spaced(t("search.in", { name: t(`page.${name}`) })),
  icon,
  also,
});
const inFolder = (name: string): Known => ({
  text: `folder:"${name}"`,
  label: spaced(t("search.in", { name })),
  icon: "folder",
});
const files = (): Known => ({
  text: "has:file",
  label: t("search.files"),
  icon: "paperclip",
  also: "attachments, 附件",
});
const unread = (): Known => ({ text: "is:unread", label: t("unread"), icon: "mail", also: "未读" });
const lately = (): Known => ({ text: "newer_than:7d", label: t("search.week"), icon: "calendar", also: "recent" });

/** The last years and months. */
function times(): Known[] {
  const [thisYear, thisMonth] = [new Date().getFullYear(), new Date().getMonth()];
  const years = Array.from({ length: 10 }, (_, ago): Known => ({
    text: `on:${thisYear - ago}`,
    label: year(new Date(thisYear - ago, 0).getTime()),
    icon: "calendar",
    also: ["this year, 今年", "last year, 去年"][ago],
  }));
  const months = Array.from({ length: 24 }, (_, ago): Known => {
    const first = new Date(thisYear, thisMonth - ago);
    const number = first.getMonth() + 1;
    return {
      text: `on:${first.getFullYear()}-${two(number)}`,
      label: month(first.getTime()),
      icon: "calendar",
      also: `${number}月, ${["this month, 本月, 这个月", "last month, 上月, 上个月"][ago] ?? ""}`,
    };
  });
  return [...years, ...months];
}

const known = (folders: string[]): Known[] => [
  files(),
  { text: "has:pdf", label: t("search.pdf"), icon: "file-text" },
  { text: "has:image", label: t("search.images"), icon: "image", also: "images, photos, 图片, 照片" },
  { text: "has:document", label: t("search.documents"), icon: "file-text", also: "word, 文档" },
  { text: "has:spreadsheet", label: t("search.spreadsheets"), icon: "file-text", also: "excel, tables, 表格" },
  { text: "has:presentation", label: t("search.slides"), icon: "file-text", also: "powerpoint, keynote, 演示文稿" },
  { text: "has:video", label: t("search.videos"), icon: "video", also: "视频" },
  { text: "has:audio", label: t("search.audio"), icon: "file", also: "recordings, 录音" },
  unread(),
  { text: "is:pinned", label: t("pinned"), icon: "pin", also: "starred, flagged, 星标" },
  { text: "is:priority", label: t("part.priority"), icon: "user-round-star", also: "vip, important, 重要" },
  { text: "is:unanswered", label: t("search.unanswered"), icon: "reply", also: "没回, 未回复" },
  { text: "is:person", label: t("part.people"), icon: "user-round" },
  { text: "is:invitation", label: t("part.invitations"), icon: "calendar-clock", also: "meetings, 会议" },
  { text: "is:notice", label: t("part.notices"), icon: "bell", also: "notifications, 通知" },
  { text: "is:newsletter", label: t("part.newsletters"), icon: "newspaper", also: "subscriptions, 订阅" },
  inPlace("inbox", "inbox", "收件箱"),
  inPlace("later", "alarm-clock", "snoozed, 稍后"),
  inPlace("done", "circle-check", "archive, 归档"),
  inPlace("sent", "send", "已发送, 发件箱"),
  inPlace("spam", "octagon-alert", "junk, 垃圾"),
  inPlace("trash", "trash-2", "bin, 回收站, 废纸篓"),
  ...folders.map(inFolder),
  { text: "on:today", label: t("time.today"), icon: "calendar", also: "今天" },
  { text: "on:yesterday", label: t("time.yesterday"), icon: "calendar", also: "昨天" },
  lately(),
  { text: "newer_than:30d", label: t("search.month"), icon: "calendar" },
  ...times(),
];

/** What is asked for most: only what lies where one was, what has files, is not read yet or came lately. */
export function usual(page: string, folder: string | null): Filter[] {
  const here = folder ? `folder:"${folder}"` : page === "pinned" ? "is:pinned" : `in:${page}`;
  const place = known(folder ? [folder] : []).filter(({ text }) => text === here);
  return [...place, files(), unread(), lately()];
}

/**
 * What somebody may mean who typed these words: whom, or what, the last of them name, or begin to. After an operator it
 * is all that can follow.
 */
export function offers({ words, filters }: Search, folders: string[]): Offer[] {
  /** For a filter in the place of the words from there on. */
  const offer = (from: number, filter: Filter, look: Partial<Offer>): Offer => ({
    id: filter.text,
    label: filter.label,
    ...look,
    words: words.slice(0, from),
    filters: narrowed(filters, filter),
  });
  // A letter is from one person, so another one is somebody it went to as well.
  const other = (): By => (filters.some(({ who }) => who?.by === "from") ? "with" : "from");
  const people = (typed: string, from: number, by = other(), most = 3) =>
    engine
      .correspondents(typed, most)
      .map(({ name, address, domain }) => ({
        who: domain ? { name: "", address: domain } : { name, address },
        address,
      }))
      .filter(({ who }) => !filters.some((one) => one.who?.address === who.address))
      .map(({ who, address }) => {
        const [aside, company] = who.address === address ? [who.name && address] : [t("search.company"), address];
        return offer(from, lettersOf(who, by), { label: nameOf(who), aside, who, company });
      });
  const others = (typed: string, from: number, some = known(folders)) =>
    some
      .filter(({ text, label, also }) =>
        goesBy([label, text.replace(/^\w+:"?/, ""), ...(also?.split(", ") ?? [])], typed),
      )
      .filter(({ text }) => !filters.some((one) => one.text === text))
      .map(({ text, label, icon }) => offer(from, { text, label }, { icon }));

  const last = words.search(/\S*$/);
  const [, operator, value = ""] = /^(\w+):(.*)$/.exec(words.slice(last).toLowerCase()) ?? [];
  switch (operator) {
    case "from":
    case "to":
    case "with":
      return people(value, last, operator, 6);
    case "before":
    case "after": {
      const than = ({ text, label, ...one }: Known): Known => ({
        ...one,
        text: text.replace("on:", `${operator}:`),
        label: t(`search.${operator}`, { time: label }),
      });
      return others(value, last, times().map(than)).slice(0, 12);
    }
    case "has":
    case "is":
    case "in":
    case "on": {
      const follows = ({ text }: Known) =>
        text.startsWith(`${operator}:`) || (operator === "in" && text.startsWith("folder:"));
      return others(value, last, known(folders).filter(follows)).slice(0, 12);
    }
  }
  // Names may be of several words.
  const starts = [...words.matchAll(/(?<!\S)\S/g)].map(({ index }) => index).slice(-3);
  for (const from of starts) {
    const typed = words.slice(from).trim().toLowerCase();
    const says = /\p{Script=Han}/u.test(typed) ? 3 : typed.length;
    const found = [...(says > 1 ? people(typed, from) : []), ...(says > 2 ? others(typed, from).slice(0, 2) : [])];
    if (found.length) return found;
  }
  return [];
}

/** How many searches are kept to begin with again, and how many people are there to begin with. */
const KEPT = 4;
const PEOPLE = 6;

const recent = computed<Search[]>(() => JSON.parse(searches()));

/** Keeps a search that led to a letter. */
export function keepSearch({ words, filters }: Search) {
  const search = JSON.stringify({ words: words.trim(), filters });
  const others = recent().map((one) => JSON.stringify(one));
  setSearches(`[${[...new Set([search, ...others])].slice(0, KEPT).join()}]`);
}
export const forgetSearches = () => setSearches("[]");

/** What a search is begun with: one of the last ones again, or whom the user writes with most. */
export const beginnings = (): Offer[] => [
  ...recent().map((search): Offer => {
    const label = [...search.filters.map((filter) => filter.label), search.words].filter(Boolean).join(" · ");
    return { ...search, id: JSON.stringify(search), label, icon: "clock" };
  }),
  ...engine
    .contacts("")
    .slice(0, PEOPLE)
    .map(({ name, address }): Offer => {
      const who = { name, address };
      return { words: "", filters: [lettersOf(who)], id: address, label: nameOf(who), who };
    }),
];

/** Asks for one thing at a time, and of what comes up meanwhile only for the last. */
export function latest<What, Answer>(
  ask: (what: What) => Promise<Answer>,
  tell: (answer: Answer, what: What) => void,
): (what: What) => Promise<void> {
  let next: { what: What } | null = null;
  let asking: Promise<void> | null = null;
  async function goOn() {
    while (next) {
      const { what }: { what: What } = next;
      next = null;
      const answer = await ask(what);
      if (!next) tell(answer, what);
    }
    asking = null;
  }
  return (what) => {
    next = { what };
    return (asking ??= goOn());
  };
}
