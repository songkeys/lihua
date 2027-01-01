// Pictures of the app on its sample mail, for looking at it. They go to .nsh/look:
//   LIHUA_DATA_DIR=$(mktemp -d) nsh test pictures/look.test.tsx --target macos --headless --filter "home light"
import { type App, open, test } from "nsh/test";

type Scene = (app: App, take: (what: string, after?: number, window?: string) => Promise<void>) => Promise<void>;
type Size = { width: number; height: number; textSize?: string };

/** What the interface calls what is pressed and written in here, in English. */
const english: Record<string, string> = {
  先用示例邮件试试: "Try with Sample Emails",
  写信: "Write",
  发给: "To",
  主题: "Subject",
  "写点什么…": "Write…",
  "选个日子…": "Pick a day…",
  写一个时间: "Type a time",
  明天下午三点: "tomorrow 3pm",
  改天: "some day",
  晚上: "Evening",
  下个月: "Next month",
  归档: "archive",
  林: "mei",
  林梅: "Mei Lin",
  小姨: "Auntie",
  自己写: "Write my own",
  文字样式: "Text Style",
  通知: "Updates",
  发票: "invoice",
  的: "the",
  稍后提醒: "Later",
  定时发送: "Send Later",
  "放回，海港银行": "Put Back, Harbour Bank",
  "7 封信": "7 emails",
  全部放回: "Put All",
  看草稿: "View Draft",
  搜索: "Search",
  只在这封信里找: "Find in this email",
  命令: "Commands",
  设置: "Settings",
  通用: "General",
  邮箱: "Accounts",
  发件人: "Senders",
  "AI 助手": "AI assistants",
  滑动手势: "Swipes",
  快捷键: "Shortcuts",
  开发工具: "Devtools",
  签名: "Signatures",
  "新签名…": "New Signature…",
  "签名，不签名": "Signature, No Signature",
  存储: "Save",
  "添加邮箱…": "Add Email Account…",
  我的邮箱是: "My email is",
  "@qq.com": "@gmail.com",
  授权码: "app password",
  密码: "password",
  继续: "Continue",
  返回: "Back",
  这台设备: "This device",
  自己的服务器: "Your own server",
  我知道服务器地址: "I know the server addresses",
  还有: "Show",
  铁路订票: "Rail Tickets",
  周日边栏: "The Sunday Margin",
  街角面包店: "Corner Bakery",
  纸墨铺子: "Paper & Ink",
  带着纸样去码头: "The pier, with the paper signs",
  参加: "Accept",
  发件人和收件人: "Everybody on this email",
  更多操作: "More actions",
  "交给 AI 助手": "Ask an AI Assistant",
  文件夹: "Folders",
  笔友: "Pen pals",
  "新建文件夹…": "New Folder…",
  "重命名文件夹…": "Rename Folder…",
  "放进文件夹…": "Move to Folder…",
  "放进哪个文件夹？": "Which folder?",
  信纸: "Letterhead",
  设为重要发件人: "Prioritize Sender",
  "那就读短的，周四我带两本来。": "A short one, then. I can bring two copies on Thursday.",
  已处理: "Done",
  海港银行: "Harbour Bank",
};
let zh = true;
const say = (word: string) => (zh ? word : (english[word] ?? word));

const press = async (app: App, ...keys: string[]) => {
  for (const key of keys) await app.keyboard.press(key);
};

/** With a pointer that was there before it pressed, so that the tooltip is gone. */
const point = async (app: App, what: string) => {
  await app.hover(what);
  await app.wait(300);
  await app.press(what);
};

/** A letter in the list, by who wrote it. */
const from = (name: string) => `label:/(^|，|, )${say(name)}(，|, |、)/ >> nth=0`;
const BODY = () => `label:${say("写点什么…")}`;

const scenes: Record<string, Scene> = {
  /** Only with an empty mail folder: from the second picture on somebody has looked around already. */
  async welcome(app, take) {
    await take("welcome");
    await answer(app, take, "first");
    await app.press(say("返回"));
    await app.press(say("自己的服务器"));
    await take("first-server");
  },
  async home(app, take) {
    await take("home", 0);
    await press(app, "j", "j");
    await take("letter");
    await press(app, "shift+j", "shift+j");
    await take("several");
  },
  /** One with files, what is further down in one, and an older one of the same conversation. */
  async letter(app, take) {
    await app.press(from("林梅"));
    await take("letter-files");
    await press(app, "space");
    await take("letter-end");
    await app.press(from("Tom Whitfield"));
    await app.press("label:/Your letter made my week/");
    await take("letter-older");
    await app.press(from("小姨"));
    await take("letter-short");
  },
  /** A sign-in code that was just copied: in the list, and in its letter. */
  async code(app, take) {
    const copy = "label:/^(复制|Copy code) .*482 913/";
    await point(app, `${copy} >> nth=0`);
    await take("code-list", 300);
    await point(app, `${copy} >> nth=1`);
    await take("code-letter", 300);
  },
  /** What an assistant wrote, and an answer of one's own in its place. */
  async assistant(app, take) {
    await app.press(from("Tom Whitfield"));
    await app.wait(500);
    await press(app, "r");
    await take("ai");
    await app.press(say("自己写"));
    await app.type(BODY(), "The sofa is yours.");
    await take("ai-own");
    await press(app, "escape");
    await take("ai-folded");
  },
  async reply(app, take) {
    await app.press(from("林梅"));
    await app.wait(500);
    await press(app, "r");
    await take("reply-blank");
    await app.type(BODY(), "选 B。箭头一眼就能看见，颜色也和码头那边的牌子分得开。");
    await take("reply");
    await app.press(`label:${say("文字样式")}`);
    await take("reply-formats");
    await press(app, "escape");
    await take("reply-kept");
    await press(app, "f");
    await take("forward");
  },
  /** A conversation in which the user wrote last: once that has left, when one comes back to it, and among what is done. */
  async answered(app, take) {
    const group = "label:/Peter(, |、)Leslie/ >> nth=0";
    await app.press(group);
    await app.wait(500);
    await press(app, "r");
    await app.type(BODY(), say("那就读短的，周四我带两本来。"));
    await press(app, "mod+shift+enter");
    await take("answered", 12_000);
    await press(app, "j");
    await app.wait(900);
    await app.press(group);
    await take("answered-back");
    await app.press("label:/^Peter Novak(，|, )/");
    await take("answered-older");
    await press(app, "e");
    await app.press(`role:tab[${say("已处理")}]`);
    await app.wait(700);
    await app.press(group);
    await take("answered-done");
  },
  async stranger(app, take) {
    await app.press(from("Yuki Tanaka"));
    await take("stranger");
  },
  /** One to a single meeting and one to a series, and what is said to it. */
  async invitation(app, take) {
    await app.press(`label:/${say("带着纸样去码头")}/`);
    await take("invitation");
    await app.press("label:/Reading group: Lu Xun/");
    await take("invitation-series");
    await app.press(say("参加"));
    await take("invitation-answering");
    await take("invitation-answered", 12_000);
  },
  /** Whoever a letter names, on their cards. */
  async people(app, take) {
    await app.press(from("林梅"));
    await app.wait(700);
    await app.press("label:/^(林梅|Mei Lin)(，|, )mei/ >> nth=0");
    await take("people-card");
    await press(app, "escape");
    await app.press(`label:/${say("发件人和收件人")}/ >> nth=0`);
    await take("people-all");
    await app.press(`label:/${say("带着纸样去码头")}/`);
    await app.wait(700);
    await app.press("label:/^(韩立新|Jonas Weber)/ >> nth=0");
    await take("people-guest");
    await press(app, "escape");
    await app.press("label:/Peter(, |、)Leslie/ >> nth=0");
    await app.wait(700);
    await app.press(`label:/${say("发件人和收件人")}/ >> nth=0`);
    await take("people-many");
  },
  async write(app, take) {
    await app.press(say("写信"));
    await take("write");
    await app.type(`label:${say("发给")}`, "mei");
    await take("write-to", 500);
    await press(app, "enter");
    await app.type(`label:${say("主题")}`, "周五见？");
    await app.type(BODY(), "我订了老地方，七点。");
    await take("write-full", 500);
    await press(app, "mod+enter");
    await take("write-sent", 0);
    await take("write-after", 1500);
  },
  async later(app, take) {
    const field = `label:${say("写一个时间")}`;
    await app.hover("label:/Leslie Grant/ >> nth=0");
    await app.wait(300);
    // The first is over the letter, the second in the row.
    await point(app, `label:${say("稍后提醒")} >> nth=1`);
    await take("later-row");
    await app.type(field, say("明天下午三点"));
    await take("later-typed");
    await app.clear(field);
    await app.type(field, say("改天"));
    await take("later-unknown");
    await press(app, "escape", "escape", "down");
    await app.wait(700);
    await press(app, "h");
    await take("later");
    await app.press(say("选个日子…"));
    await take("later-day");
    await app.press(say("晚上"));
    await app.press(`label:${say("下个月")}`);
    // The pointer stays on the day it picked.
    await app.press("text:15");
    await take("later-evening");
    await press(app, "escape", "escape");
    await app.press(say("写信"));
    await app.wait(900);
    await app.type(`label:${say("发给")}`, "mei");
    await app.wait(500);
    await press(app, "enter");
    await app.type(`label:${say("主题")}`, "周五晚上");
    await app.type(`label:${say("写点什么…")}`, "我订了老地方，七点。");
    await point(app, `label:${say("定时发送")}`);
    await take("later-send");
  },
  /** What can be done with a letter in the list, the open one and one of a conversation, and with the mailboxes. */
  async menus(app, take) {
    await app.press(from("Tom Whitfield"));
    await app.wait(700);
    await app.rightClick(from("小姨"));
    await take("menu-row");
    await press(app, "down", "down");
    await take("menu-row-keys", 300);
    await press(app, "escape");
    await point(app, `label:${say("更多操作")} >> nth=0`);
    await take("menu-more");
    await press(app, "escape");
    await point(app, `label:${say("交给 AI 助手")}`);
    await take("menu-ask");
    await press(app, "escape");
    await app.rightClick("label:/Your letter made my week/");
    await take("menu-letter");
    await press(app, "escape");
    await app.press(`role:button[/^${say("邮箱")}/]`);
    await take("menu-cat");
  },
  /** Those whose letters come first: in the menu of one, in the list, on their card and in the settings. */
  async priority(app, take) {
    for (const name of ["海港银行", "小姨"]) {
      await app.press(from(name));
      await app.rightClick(from(name));
      if (name === "小姨") await take("priority-menu");
      await app.press(`role:menuitem[${say("设为重要发件人")}]`);
    }
    await app.scroll(from("小姨"), -5000);
    await take("priority", 1200);
    await app.press(`label:/^${say("小姨")}(, |，).*@/ >> nth=0`);
    await take("priority-card");
    await press(app, "escape", "mod+,");
    await app.press(`label:${say("设置")} >> text:${say("通用")}`);
    await app.scroll(`role:header[${say("通用")}]`, 5000);
    await take("priority-settings", 600, "settings");
  },
  async folders(app, take) {
    const tab = `role:tab[${say("文件夹")}]`;
    await point(app, tab);
    await take("folders-menu");
    await app.press(`role:menuitem[${say("新建文件夹…")}]`);
    await take("folder-new");
    await press(app, "escape");
    await app.press(tab);
    await app.press(`role:menuitemradio[${say("笔友")}]`);
    await take("folder-page");
    await app.press(`role:button[${say("笔友")}]`);
    await take("folder-title");
    await app.press(`role:menuitem[${say("重命名文件夹…")}]`);
    await take("folder-rename");
    await press(app, "escape", "mod+1");
    await app.rightClick(from("小姨"));
    await app.press(`role:menuitem[${say("放进文件夹…")}]`);
    await take("folder-row");
    await app.type(`label:${say("放进哪个文件夹？")}`, say("信纸"));
    await take("folder-typed");
    await press(app, "escape", "v");
    await take("folder-letter");
  },
  async done(app, take) {
    await app.press(from("林梅"));
    await app.wait(700);
    await press(app, "e");
    await take("done-0", 0);
    await take("done-1", 1200);
  },
  async pages(app, take) {
    for (const [key, page] of [
      ["2", "later"],
      ["3", "done"],
      ["4", "pinned"],
      ["5", "sent"],
      ["6", "drafts"],
      ["7", "trash"],
      ["8", "spam"],
    ]) {
      await press(app, `mod+${key}`);
      await take(`page-${page}`);
    }
  },
  async log(app, take) {
    await press(app, "a");
    await take("log");
    await app.press(say("7 封信"));
    await take("log-read");
    await app.press(say("7 封信"));
    await app.press(`label:${say("放回，海港银行")}`);
    await take("log-one");
    await app.press(`label:/^${say("全部放回")}/ >> nth=0`);
    await take("log-all");
    await app.press(`text:${say("看草稿")} >> nth=0`);
    await take("log-answer");
  },
  /** What machines send, and letters that have a layout of their own. */
  async machines(app, take) {
    await app.press(`label:/^${say("通知")} \\d/`);
    await take("machines");
    await app.press(from("铁路订票"));
    await take("ticket", 1500);
    // Early in the day more of them are from before today, and folded away.
    const more = `label:/${say("还有")} \\d/`;
    if (app.shows(more)) await app.press(more);
    for (const [name, what] of [
      ["周日边栏", "newsletter"],
      ["街角面包店", "receipt"],
      ["纸墨铺子", "advert"],
    ]) {
      await app.press(from(name));
      await take(what);
    }
  },
  /** What it begins with, whom and what it offers, and what it finds. */
  async search(app, take) {
    const field = `label:${say("搜索")}`;
    await press(app, "/");
    await take("search");
    await app.type(field, say("林"));
    await take("search-offers");
    await press(app, "down", "enter");
    await take("search-person");
    await app.type(field, "has:");
    await take("search-operator");
    await app.clear(field);
    await press(app, "backspace");
    await app.type(field, say("的"));
    await take("search-best");
    await app.clear(field);
    await app.type(field, say("发票"));
    await take("search-found");
    await press(app, "enter");
    await take("search-open");
    await app.clear(field);
    await app.type(field, "zeppelin");
    await take("search-nothing");
    await press(app, "escape", "/");
    await take("search-again");
  },
  /** What is looked for in the open letter alone: in the others of its conversation too, and in one that is a page. */
  async find(app, take) {
    await app.press(from("Tom Whitfield"));
    await app.wait(700);
    await press(app, "mod+f");
    await take("find-begin");
    await app.type(`label:${say("搜索")}`, "letter");
    await take("find-offer");
    await press(app, "mod+f");
    await take("find");
    await press(app, "down");
    await take("find-folded");
    // The first goes back to what was found in all mail, where the word was typed.
    await press(app, "escape", "escape");
    await app.press(`label:/^${say("通知")} \\d/`);
    await app.press(from("周日边栏"));
    await app.wait(1500);
    await press(app, "mod+f", "mod+f");
    await app.type(`label:${say("只在这封信里找")}`, say("的"));
    await take("find-page");
    await press(app, "down", "down", "down", "down", "down", "down");
    await take("find-page-end");
  },
  async palette(app, take) {
    const field = `label:${say("命令")}`;
    await press(app, "mod+k");
    await take("palette");
    for (const [name, text] of [
      ["commands", "归档"],
      ["letters", "发票"],
      ["person", "林"],
    ]) {
      await app.type(field, say(text));
      await take(`palette-${name}`);
      await app.clear(field);
    }
    await press(app, "escape", "down", "down", "shift+down", "shift+down", "mod+k");
    await take("palette-several");
    await press(app, "escape", "escape", "enter");
    await app.wait(700);
    await press(app, "mod+k");
    await take("palette-open");
    await press(app, "escape", "escape", "a", "mod+k");
    await take("palette-nothing");
  },
  async clear(app, take) {
    await press(app, "mod+a", "e");
    await take("clear", 1500);
  },
  async settings(app, take) {
    await press(app, "mod+,");
    for (const [section, name] of [
      ["通用", "general"],
      ["邮箱", "accounts"],
      ["发件人", "senders"],
      ["签名", "signatures"],
      ["AI 助手", "agents"],
      ["滑动手势", "swipes"],
      ["快捷键", "shortcuts"],
      ["开发工具", "devtools"],
    ]) {
      await app.press(`label:${say("设置")} >> text:${say(section)}`);
      await take(`settings-${name}`, 600, "settings");
      if (name === "accounts") await app.press("text:lihua@paperboat.example");
      await app.scroll(`role:header[${say(section)}]`, 5000);
      await take(`settings-${name}-end`, 600, "settings");
    }
  },
  /** One of the user's own HTML: while it is written, among the others, and under a letter in place of none. */
  async signatures(app, take) {
    const cell = "padding:0 16px;font-family:Georgia,serif";
    const own = `<table><tr><td style="font-size:40px;color:#c65f2f">华</td><td style="${cell}"><b>Li Hua</b><br>Northlane</td></tr></table>`;
    await press(app, "mod+,");
    await app.press(`label:${say("设置")} >> text:${say("签名")}`);
    await app.press(say("新签名…"));
    await take("signature-words", 500, "settings");
    await app.press("label:HTML");
    await app.paste("label:HTML >> nth=0", { text: own });
    await take("signature-html", 1500, "settings");
    await app.press(say("存储"));
    await take("signatures", 900, "settings");
    await press(app, "mod+w", "mod+n");
    await app.type(BODY(), say("那就读短的，周四我带两本来。"));
    await app.press(`label:${say("签名，不签名")}`);
    await take("signature-menu", 500);
    await app.press("role:menuitemradio >> nth=1");
    await take("signature-letter", 1200);
  },
  async signin(app, take) {
    await answer(app, take, "add");
  },
  /** What the sheet says to addresses that it cannot do much with. One of them it looks for on the network. */
  async addresses(app, take) {
    const address = `label:${say("我的邮箱是")}`;
    await add(app);
    await app.type(address, "hua@outlook.com");
    await take("add-outlook");
    await app.clear(address);
    // Its mail is at Microsoft, and whoever works there may have to ask somebody.
    await app.type(address, "hua@microsoft.com");
    await app.press(say("继续"));
    await app.waitFor("text:Microsoft 365");
    await take("add-company");
    await app.clear(address);
    await app.type(address, "hua@yahoo.com");
    await take("add-other");
    await app.clear(address);
    await app.type(address, "hua@lihua.invalid");
    await app.press(say("继续"));
    await take("add-looking", 60);
    await app.wait(4000);
    await take("add-lost");
    await app.press(say("我知道服务器地址"));
    await take("add-by-hand");
  },
};

/** Begins to add a mailbox whose mail stays here: no picture asks lihua.app for anything. */
async function add(app: App, take?: () => Promise<void>) {
  await app.press(say("添加邮箱…"));
  await take?.();
  await app.press(say("这台设备"));
  await app.press(say("继续"));
}

/** Fills in the sheet that asks for a mailbox. It is never sent off: that would be a real account. */
async function answer(app: App, take: Parameters<Scene>[1], name: string) {
  const address = `label:${say("我的邮箱是")}`;
  await add(app, () => take(`${name}-place`));
  await take(`${name}-blank`);
  await app.type(address, "hua");
  await take(`${name}-endings`, 300);
  await app.press(say("@qq.com"));
  await take(`${name}-known`);
  await app.type(`label:${say("授权码")}`, "abcdefghijklmnop");
  await take(`${name}-full`, 300);
}

const sizes: Record<string, Size> = {
  "": { width: 1320, height: 840 },
  small: { width: 960, height: 600 },
  /** What it opens with on a laptop. */
  usual: { width: 1000, height: 745 },
  wide: { width: 1720, height: 1050 },
  /** With the largest text there is. */
  large: { width: 1320, height: 840, textSize: "larger" },
  "small-large": { width: 960, height: 600, textSize: "larger" },
};

for (const [size, { textSize = "usual", ...bounds }] of Object.entries(sizes))
  for (const [appearance, language] of [
    ["light", "zh"],
    ["dark", "zh"],
    ["light", "en"],
    ["dark", "en"],
  ] as const)
    for (const [name, scene] of Object.entries(scenes)) {
      const picture = [language === "en" && "english", size, appearance].filter(Boolean);
      const named = [name, ...picture].join(" ");
      test(
        named,
        async () => {
          const storage = { language, appearance, textSize, letterKeys: "yes" };
          // As in China and in the United States.
          const localeSettings = { hourCycle: language === "zh" ? "h23" : "h12" } as const;
          const app = await open("../App.tsx", { platform: "macos", ...bounds, storage, localeSettings });
          zh = language === "zh";
          // All pictures share one mailbox, so only the first of them is greeted.
          const look = say("先用示例邮件试试");
          if (name !== "welcome" && app.shows(`text:${look}`)) await app.press(look);
          await app.wait(900);
          await scene(app, async (what, after = 900, window) => {
            await app.wait(after);
            await (window ? app.window(window) : app).screenshot(`.nsh/look/${[...picture, what].join("-")}.png`);
          });
        },
        120_000,
      );
    }
