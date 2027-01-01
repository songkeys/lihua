// What the palette can do: what the menus do, and what is too rare for them.
import { platform } from "nsh";
import { t } from "nsh/i18n";
import type { IconName } from "../ui/icons";
import { assistants, readable } from "./assistants";
import { askFiles, filesOf } from "./enclosures";
import { askFolder, askName, askNew, drop } from "./folders";
import { askLater, laterName } from "./later";
import { answer, asked, compose, forward, intoWindow, respond, takeOut, written } from "./letters";
import * as mail from "./mail";
import type { Answer } from "./native";
import { askPrint, printItems } from "./print";
import { laidOut, turn, unsubscribe } from "./reader";
import { keyOf, type Shortcut } from "./shortcuts";
import { signIn } from "./signin";
import { offer, renews } from "./updates";
import { openSettings } from "./windows";

type Command = {
  id: string;
  label: string;
  icon: IconName;
  /** What it is about: the letters in hand, or the app. */
  about: "letters" | "app";
  /** Only there for whoever asks for it by name. */
  rare: boolean;
  shortcut?: string;
  run: () => void;
};

/** The pages in their order, each with its key. The user's folders are all in one place. */
export const pages: [mail.Page, IconName, Shortcut?][] = [
  ["inbox", "inbox", "inbox"],
  ["later", "alarm-clock", "laterPage"],
  ["done", "circle-check", "donePage"],
  ["pinned", "pin", "pinsPage"],
  ["sent", "send", "sentPage"],
  ["drafts", "file-pen", "draftsPage"],
  ["folder", "folder"],
  ["trash", "trash-2", "trashPage"],
  ["spam", "octagon-alert", "spamPage"],
];

/** What else people call these, from other mail apps. */
const also: Record<string, string> = {
  done: "archive 归档 存档 完成",
  later: "snooze remind 延后 稍后 提醒",
  moveToInbox: "unarchive 移回 取回",
  letIn: "accept 接收 允许",
  replyAll: "回复所有人",
  accepted: "accept yes rsvp 参加 接受 去",
  tentative: "maybe tentative rsvp 待定 也许",
  declined: "decline no rsvp 不参加 拒绝 不去",
  answer: "ai draft 草稿 回信",
  pin: "star flag 星标 置顶",
  mute: "静音 免打扰",
  moveToFolder: "file label 归类 标签 移动",
  unread: "read 已读 未读",
  original: "html 网页",
  window: "pop out detach 弹出 独立窗口",
  print: "pdf save export paper 打印 导出 存成",
  unsubscribe: "取消订阅",
  files: "attachments 附件 文件",
  prioritize: "vip important favorite star 星标 特别关注 优先",
  deprioritize: "vip important favorite star 星标 特别关注 优先",
  block: "blacklist 拉黑 屏蔽 黑名单",
  blockAll: "blacklist domain company 拉黑 屏蔽 黑名单 域名 公司",
  spam: "junk 垃圾",
  trash: "delete 删除 扔掉",
  compose: "new write 新邮件 写邮件",
  fetch: "refresh sync 刷新 同步 收信",
  search: "find 查找 找信",
  findHere: "search 查找 搜索",
  sweep: "归档 清理",
  empty: "erase purge delete all forever 清空 全部删除 彻底删除",
  newFolder: "create label 标签 建文件夹",
  renameFolder: "label 改名 标签",
  deleteFolder: "remove label 标签",
  addAccount: "sign in log in 登录 绑定",
  update: "upgrade version 升级 新版本",
  settings: "preferences 偏好 账号 语言 字号 快捷键",
  "go later": "snoozed 延后",
  "go done": "archive 归档 存档",
  "go pinned": "starred flagged 星标 收藏",
  "go sent": "outbox 发件箱",
  "go drafts": "草稿箱",
  "go spam": "junk 垃圾箱",
  "go trash": "bin 回收站 垃圾桶 废纸篓",
  "go activity": "log 记录 agent",
};

/** The English name beside the translated one, and all others, so that each finds a command. */
export const names = ({ id, label }: Command) => [
  label,
  id.replace(/([A-Z])/g, " $1"),
  ...(also[id]?.split(" ") ?? []),
];

/** Everything that can be done now, first of all to these letters. */
export function commands(them = mail.inHand()): Command[] {
  const out: Command[] = [];
  const add =
    (about: Command["about"], rare: boolean) =>
    (id: string, label: string, icon: IconName, run: () => void, shortcut?: string) =>
      out.push({ id, label, icon, about, rare, shortcut, run });

  const [one, ...others] = them;
  if (one) {
    const [often, rarely] = [add("letters", false), add("letters", true)];
    const stranger = them.every(mail.strange);
    /** Whether it can be answered: a letter alone, from somebody who was let in. */
    const single = !others.length && !stranger;
    const block = () => mail.block(them);

    if (stranger) {
      often("letIn", t("act.welcome"), "user-round-check", () => mail.welcome(them), keyOf("welcome"));
      often("block", t("act.block"), "ban", block, keyOf("block"));
    } else if (them.every(({ place }) => place !== "inbox")) {
      often("moveToInbox", t("act.inbox"), "inbox", () => mail.toInbox(them));
    }
    const invited = single && asked(mail.conversation());
    if (invited) {
      const say = (answer: Answer, icon: IconName, key?: string) =>
        invited.main.meeting!.answer !== answer &&
        often(answer, t(`meeting.${answer}`), icon, () => respond(mail.MAIN, answer), key);
      say("accepted", "check", keyOf("welcome"));
      say("tentative", "calendar-clock");
      say("declined", "x", keyOf("block"));
    }
    if (single) {
      if (written(one.id)[0]?.state === "waiting")
        often("answer", t("command.answer"), "bot", () => takeOut(mail.MAIN));
      const reply = one.kind === "person" ? often : rarely;
      reply("reply", t("act.reply"), "reply", () => answer(mail.MAIN, false), keyOf("reply"));
    }
    if (!them.every(mail.filed)) often("done", t("command.done"), "check", () => mail.finish(them), keyOf("done"));
    if (mail.defers(them))
      often("later", t(`${laterName(them)}…`), "alarm-clock", () => askLater(them), keyOf("later"));
    if (single) {
      rarely("replyAll", t("act.replyAll"), "reply-all", () => answer(mail.MAIN, true), keyOf("replyAll"));
      often("forward", t("act.forward"), "forward", () => void forward(mail.MAIN), keyOf("forward"));
    }
    const unread = them.some((thread) => thread.unread);
    const [read, how] = [t(unread ? "act.read" : "act.unread"), unread ? "mail-open" : "mail"] as const;
    (others.length ? often : rarely)("unread", read, how, () => mail.toggleRead(them), keyOf("read"));
    if (!stranger) {
      const [pinned, muted] = [them.every((thread) => thread.pinned), them.every((thread) => thread.muted)];
      const pin = pinned ? "pin-off" : "pin";
      if (them.some(mail.keeps))
        rarely("pin", t(pinned ? "act.unpin" : "act.pin"), pin, () => mail.togglePin(them), keyOf("pin"));
      rarely("mute", t(muted ? "act.unmute" : "act.mute"), muted ? "bell" : "bell-off", () => mail.toggleMute(them));
      rarely("moveToFolder", t("act.folder…"), "folder", () => askFolder(them), keyOf("folder"));
      for (const folder of mail.foldersFor(them)) {
        const there = them.every(({ folders }) => folders.includes(folder));
        const label = t(there ? "command.unfile" : "command.file", { folder });
        rarely(`${folder} folder`, label, "folder", () => mail.toFolder(folder, them));
      }
    }
    const message = mail.conversation()?.main;
    if (message?.page && !message.outgoing) {
      const way = laidOut(message) ? "act.words" : "act.original";
      rarely("original", t(way), "newspaper", () => turn(message));
    }
    if (printItems(mail.MAIN).length)
      rarely("print", t("print…"), "printer", () => askPrint(mail.MAIN), keyOf("print"));
    if (message?.unsubscribe && !message.outgoing)
      often("unsubscribe", t("act.unsubscribe"), "mail-x", () => unsubscribe(message));
    const open = mail.conversation();
    if (open && filesOf(open).length) rarely("files", t("command.files"), "paperclip", () => askFiles(mail.MAIN));
    if (readable(them))
      for (const { name, ask } of assistants(them))
        rarely(`ask ${name} ai assistant 助手`, t("ask.one", { name }), "bot", ask);
    if (single && mail.keeps(one)) {
      if (one.priority)
        rarely("deprioritize", t("act.deprioritize"), "star-off", () => mail.prioritize(one.priority!, false));
      else if (mail.fromOthers(one))
        rarely("prioritize", t("act.prioritize"), "user-round-star", () => mail.prioritize(one.address));
    }
    if (!stranger && them.every(mail.fromOthers)) rarely("block", t("act.block"), "ban", block);
    const domain = others.length ? null : mail.blockable(one);
    if (domain) rarely("blockAll", t("act.block.all", { domain }), "shield-ban", () => mail.block(them, `@${domain}`));
    if (!them.every(({ place }) => place === "spam"))
      rarely("spam", t("act.spam"), "octagon-alert", () => mail.spam(them));
    if (!them.every(({ place }) => place === "trash"))
      often("trash", t("act.trash"), "trash-2", () => mail.trash(them), keyOf("trash"));
  }

  const [often, rarely] = [add("app", false), add("app", true)];
  const apart = platform.desktop && intoWindow(mail.MAIN);
  if (apart) rarely("window", t("act.window"), "external-link", apart, keyOf("window"));
  often("compose", t("compose"), "square-pen", () => compose(), keyOf("compose"));
  if (mail.mailbox() === "own") often("fetch", t("fetch"), "refresh-cw", mail.fetchMail, keyOf("fetch"));
  rarely("search", t("search"), "search", mail.find, keyOf("search"));
  if (mail.legible()) rarely("findHere", t("find.menu"), "text-search", mail.findHere);
  if (mail.undoable()) rarely("undo", t("undo"), "undo-2", () => mail.undo(), keyOf("undo"));
  // With nothing in hand, somewhere to go is what is left.
  const leads = one ? rarely : often;
  const to = (page: string) => t("command.go", { page });
  for (const [page, icon, key] of pages) {
    if (page === "folder") continue;
    const offer = page === "spam" || page === "trash" ? rarely : leads;
    offer(`go ${page}`, to(t(`page.${page}`)), icon, () => mail.go(page), key && keyOf(key));
  }
  for (const folder of mail.folders()) rarely(`go ${folder}`, to(folder), "folder", () => mail.go("folder", folder));
  rarely("newFolder", t("folder.new…"), "folder-plus", askNew);
  if (mail.page() === "folder") {
    rarely("renameFolder", t("folder.rename…"), "folder-pen", askName);
    rarely("deleteFolder", t("folder.delete…"), "trash-2", () => void drop());
  }
  if (mail.agents().length)
    rarely("go activity", t("command.activity"), "bot", () => mail.go("activity"), keyOf("activity"));
  if (mail.clears()) rarely("empty", t("clear.page…", { page: mail.pageName() }), "trash-2", () => void mail.clear());
  if (mail.counts().old) rarely("sweep", t("command.old"), "check-check", () => mail.sweep("old"));
  rarely("addAccount", t("account.add…"), "plus", () => signIn());
  if (renews) rarely("update", offer().label, "download", offer().run);
  often("settings", t("settings…"), "settings", () => openSettings(), keyOf("settings"));
  return out;
}
