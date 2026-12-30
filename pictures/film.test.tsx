// Pictures of what moves, one after the other: the clock only moves as the test moves it. They go to .nsh/film:
//   LIHUA_DATA_DIR=$(mktemp -d) nsh test pictures/film.test.tsx --target macos --headless --filter "film done light"
import { type App, open, test } from "nsh/test";

const TIMES = [0, 33, 67, 100, 150, 200, 267, 350, 450, 600];

type Film = { first?: boolean; before?: (app: App) => Promise<unknown>; go: (app: App) => Promise<unknown> };

const key =
  (...keys: string[]) =>
  async (app: App) => {
    for (const one of keys) await app.keyboard.press(one);
  };
const on = (what: string) => (app: App) => app.press(what);
/** One after the other, each once what the last one set off lies still. */
const then =
  (...steps: ((app: App) => Promise<unknown>)[]) =>
  async (app: App) => {
    for (const step of steps) {
      await step(app);
      await app.clock!.runFor(900);
    }
  };

const written = async (app: App) => {
  await then(on("写信"))(app);
  await app.type("label:发给", "mei");
  await app.keyboard.press("enter");
  await app.type("label:主题", "周五见？");
  await app.type("label:写点什么…", "我订了老地方，七点。");
};

/** Has whoever wrote the open letter come first, or no longer, but for the last key. */
const vip = async (app: App) => {
  await app.keyboard.press("mod+k");
  await app.type("label:命令", "vip");
};

const said = (app: App) => app.type("label:写点什么…", "好，周五见。");

const films: Record<string, Film> = {
  // The letter that greets, and the sheet to sign in on.
  start: { first: true, go: on("先用示例邮件试试") },
  greet: { first: true, go: on("添加邮箱…") },
  ungreet: { first: true, before: on("添加邮箱…"), go: key("escape") },
  known: {
    first: true,
    before: async (app) => {
      await then(on("添加邮箱…"))(app);
      await app.type("label:我的邮箱是", "hua");
    },
    go: on("@qq.com"),
  },
  add: { go: on("添加邮箱…") },
  unadd: { before: on("添加邮箱…"), go: key("escape") },
  // From one letter to another.
  next: { go: key("down") },
  previous: { before: then(key("down"), key("down")), go: key("up") },
  pick: { go: on("label:/楼下那只狸花猫/ >> nth=0") },
  behind: { go: (app) => app.press("label:/^下一封/ >> nth=1", { position: { x: 550, y: 200 } }) },
  // Away with them, and back.
  done: { before: key("down"), go: key("mod+e") },
  undone: { before: then(key("down"), key("mod+e")), go: key("mod+z") },
  row: {
    before: (app) => app.hover("label:/沈若澜/ >> nth=0"),
    go: on("label:处理完 >> nth=1"),
  },
  pin: { before: key("down", "down"), go: key("mod+shift+p") },
  unpin: { before: then(key("down", "down"), key("mod+shift+p")), go: key("mod+shift+p") },
  first: { before: then(key("down", "down", "down"), vip), go: key("enter") },
  unfirst: { before: then(key("down", "down", "down"), vip, key("enter"), vip), go: key("enter") },
  two: { before: key("down"), go: key("shift+down") },
  three: { before: then(key("down"), key("shift+down")), go: key("shift+down") },
  one: { before: then(key("down"), key("shift+down", "shift+down")), go: key("escape") },
  gone: { before: then(key("down"), key("shift+down", "shift+down")), go: key("mod+e") },
  last: { before: then(...Array.from({ length: 10 }, () => key("mod+e"))), go: key("mod+a", "mod+e") },
  // Writing back.
  reply: { before: key("down"), go: key("mod+r") },
  unreply: { before: then(key("down"), key("mod+r")), go: key("escape") },
  answered: { before: then(key("down"), key("mod+r"), said), go: key("mod+enter") },
  stays: { before: then(key("down"), key("mod+r"), said, on("role:checkbox")), go: key("mod+enter") },
  dropped: { before: then(key("down"), key("mod+r"), said), go: on("删除草稿") },
  undropped: { before: then(key("down"), key("mod+r"), said, on("删除草稿")), go: key("mod+z") },
  // One that asks for no answer, and has no blue sheet until it gets one.
  bare: { before: on("label:/你的登录验证码/ >> nth=0"), go: key("mod+r") },
  unbare: { before: then(on("label:/你的登录验证码/ >> nth=0"), key("mod+r")), go: key("escape") },
  look: { before: key("down", "down"), go: on("看草稿") },
  own: { before: then(key("down", "down"), on("看草稿")), go: on("自己写") },
  settle: { before: then(key("down", "down"), on("看草稿")), go: key("mod+enter") },
  // Something new.
  write: { go: on("写信") },
  aside: { before: written, go: key("escape") },
  send: { before: written, go: key("mod+enter") },
  unsend: { before: then(written, key("mod+enter")), go: on("撤销") },
  // Elsewhere.
  unfold: { before: key("down", "down"), go: on("label:/Your letter made my week/") },
  search: { go: on("搜索") },
  found: { before: on("搜索"), go: (app) => app.type("label:搜索", "发票") },
  page: { go: key("mod+3") },
  machines: { go: on("label:/^通知 \\d/ >> nth=0") },
  log: { go: on("AI 助手") },
  unlog: { before: on("AI 助手"), go: key("mod+1") },
  // When it is to come back. The light goes through the night.
  later: { go: key("mod+l") },
  tomorrow: { before: key("mod+l"), go: (app) => app.hover("text:明天 >> nth=0") },
  days: { before: key("mod+l"), go: on("选个日子…") },
};

// "still" is for those who want things to move less.
for (const [how, appearance] of [
  ["", "light"],
  ["", "dark"],
  ["still ", "light"],
] as const)
  for (const [name, { first, before, go }] of Object.entries(films))
    test(`film ${how}${name} ${appearance}`, async () => {
      const app = await open("../App.tsx", {
        platform: "macos",
        width: 1000,
        height: 745,
        storage: { language: "zh", appearance },
        clock: {},
        reducedMotion: how !== "",
      });
      await app.clock!.runFor(100);
      if (!first && app.shows("text:先用示例邮件试试")) await app.press("先用示例邮件试试");
      await app.clock!.runFor(1500);
      if (before) await before(app);
      await app.clock!.runFor(1500);
      app.clock!.pause();
      await app.screenshot(`.nsh/film/${how.trim()}${name}-${appearance}-before.png`);
      let now = 0;
      await go(app);
      for (const at of TIMES) {
        if (at > now) await app.clock!.runFor(at - now);
        now = at;
        await app.screenshot(`.nsh/film/${how.trim()}${name}-${appearance}-${String(at).padStart(4, "0")}.png`);
      }
    }, 90_000);
