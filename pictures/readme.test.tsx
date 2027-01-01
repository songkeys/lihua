// The pictures of the README: a letter on the desk, an answer that an agent wrote, and a letter that one is sending.
// scripts/pictures.sh takes them.
import { open, test } from "nsh/test";

for (const [language, end, look, who, subject, view, devtools, countDown] of [
  ["en", "", "Try with Sample Emails", "Tom Whitfield", "Come to Beijing", "View Draft", "Devtools", "Count Down"],
  ["zh", ".zh", "先用示例邮件试试", "小姨", "你妈生日，你几号回来", "看草稿", "开发工具", "开始倒数"],
] as const)
  for (const appearance of ["light", "dark"] as const)
    test(`${language} ${appearance}`, async () => {
      const app = await open("../App.tsx", {
        platform: "macos",
        width: 1160,
        height: 760,
        storage: { language, appearance },
        localeSettings: { hourCycle: language === "zh" ? "h23" : "h12" },
      });
      const picture = (name: string) => app.screenshot(`.nsh/readme/${name}-${appearance}${end}.png`);
      if (app.shows(`text:${look}`)) await app.press(look);
      await app.wait(1500);
      // By the keys: where the pointer lies, a row shows its buttons.
      await app.keyboard.press("down");
      await app.wait(1500);
      await picture("inbox");
      await app.press(`label:/${who}.*${subject}/ >> nth=0`);
      await app.wait(1200);
      await app.press(`label:${view}`);
      // The button that comes to lie under the pointer would say what it is for.
      await app.hover(`role:header[${subject}]`);
      await app.wait(1500);
      await picture("answer");
      await app.keyboard.press("mod+,");
      await app.press(`text:${devtools}`);
      await app.press(countDown);
      await app.press("label:/^Claude Code/");
      await app.wait(600);
      await app.window("float").screenshot(`.nsh/readme/sending-${appearance}${end}.png`);
    }, 120_000);
