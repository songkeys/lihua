// The ways to deal with a letter right where the user is told of it, in a notification or a notice, without turning to it
// first.
import { Clipboard, platform } from "nsh";
import { t } from "nsh/i18n";
import { complain, toast } from "../ui/Toast";
import { answerer } from "./assistants";
import { respondTo } from "./letters";
import { replyTo, turnTo } from "./links";
import { asks, attempt, block, catchUp, finish, type Open, showing, welcome } from "./mail";
import { type Answer, type Button, engine, type Thread, type Way } from "./native";

/** What the buttons are called. */
export const labels = (): Record<Way, string> => ({
  copy: t("alert.copy"),
  welcome: t("screener.welcome"),
  block: t("screener.block"),
  accepted: t("meeting.accepted"),
  tentative: t("meeting.tentative"),
  declined: t("meeting.declined"),
  reply: t("act.reply"),
  done: t("act.done"),
});

/** The buttons for the newest letter of a conversation. Where it can be answered, an assistant may do that too. */
export function buttons(thread: Thread): Button[] {
  const ways = engine.ways(thread.id);
  // No app may copy anything on an iPhone that is not in front.
  const front = (id: Way) => id === "reply" || (id === "copy" && platform.os === "ios");
  const all = ways.map((id) => ({ id, label: labels()[id], front: front(id) }));
  const by = ways.includes("reply") && answerer(thread);
  return by ? [{ id: "ask", label: t("alert.ask", { name: by.name }), front: false }, ...all] : all;
}

/** Deals with the newest letter of a conversation in one of these ways. */
export function deal(id: string, what: string) {
  let open: Open;
  try {
    const conversation = engine.thread(id);
    open = { ...conversation, main: conversation.messages.at(-1)! };
  } catch (error) {
    return void complain((error as Error).message);
  }
  const { thread, messages } = open;
  if (what === "welcome") return welcome([thread]);
  if (what === "block") return block([thread]);
  if (what === "ask") return answerer(thread)?.answer();
  if (what === "reply") return replyTo(id);
  if (what === "done") {
    // They were told of the newest letter, which may have come to one that lies open.
    showing(id).forEach(catchUp);
    return finish([thread]);
  }
  // Another letter may have come after the one that the user was told of.
  if (what === "copy") {
    const code = messages.findLast((letter) => !letter.outgoing && letter.code)?.code;
    if (!code) return turnTo(id);
    void Clipboard.writeText(code);
    return void toast(t("said.copied", { code }), undefined, 2500);
  }
  // That may have called the meeting off.
  const asked = messages.findLast(({ outgoing, meeting }) => !outgoing && meeting);
  if (!asked || !asks(asked.meeting)) return turnTo(id);
  respondTo({ ...open, main: asked }, what as Answer);
  if (asked === open.main) attempt(() => engine.act({ to: "read" }, [thread]));
}
