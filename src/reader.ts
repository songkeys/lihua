// What the reader can do with a message beside showing it.
import { Clipboard, openUrl, signal } from "nsh";
import { t } from "nsh/i18n";
import { toast, trying } from "../ui/Toast";
import { composeTo } from "./letters";
import { settings } from "./mail";
import { engine, type Message } from "./native";
import { senderOf, spaced } from "./text";

/** Letters the user wants to see the other way than they are shown at first. */
const turned = signal<ReadonlySet<string>>(new Set());
/** Whether a letter is shown as its sender laid it out, and not by its words alone, or by the meeting it is a form for. */
export const laidOut = ({ id, page, designed, meeting }: Message) =>
  page && (designed && !meeting?.form) !== turned().has(id);
export function turn({ id }: Message) {
  const all = new Set(turned());
  if (!all.delete(id)) all.add(id);
  turned.set(all);
}

/** Letters of which one sees now what they quote, each by the window and its id. */
export const unfolded = new Set<string>();

/** Letters whose pictures the user asked for. */
const asked = signal<ReadonlySet<string>>(new Set());
/** Whether the pictures of a letter may come from their sender's server, who then knows that it was opened. */
export const pictured = ({ id, doubtful }: Message) => (settings().remoteImages && !doubtful) || asked().has(id);
export const showPictures = ({ id }: Message) => asked.set(new Set([...asked(), id]));

/** Letters somebody looks at while the rest of them is not here, each with what tells them how that went. */
const lacking = new Map<string, (coming: Promise<null>) => void>();
let soon: ReturnType<typeof setTimeout> | undefined;

/**
 * Fetches the rest of a letter that somebody looks at. Every time takes a sign-in of its own, so what is looked at
 * together comes together, and what is only passed by does not.
 */
export const fetchRest = (id: string) =>
  new Promise<null>((resolve) => {
    lacking.set(id, resolve);
    clearTimeout(soon);
    soon = setTimeout(() => {
      const coming = engine.download([...lacking.keys()]);
      for (const tell of lacking.values()) tell(coming);
      lacking.clear();
    }, 250);
  });

/** Nobody looks at that letter any more. */
export const passBy = (id: string) => lacking.delete(id);

/** What is written on account of a letter goes out from the address that came to. */
function metAt(message: Message) {
  const { accountId, from } = engine.reply(message.id, false);
  return { accountId, from };
}

/** Follows a link that stands in a letter. */
export function openLink(url: string, message: Message) {
  if (url.startsWith("mailto:")) composeTo(url, metAt(message), message.threadId);
  else void openUrl(url);
}

/** Copies where a link leads, or the address that one writes to by it. */
export const copyLink = (url: string) => Clipboard.writeText(url.replace(/^mailto:/, ""));

/** Whether it has a button to leave the list it came by. A person's letter or a code has that in its menu alone. */
export const leavable = ({ kind, unsubscribe }: Message) =>
  unsubscribe !== null && (kind === "newsletter" || kind === "notice");

export const unsubscribe = (message: Message) =>
  trying(async () => {
    const { page } = await engine.unsubscribe(message.id);
    // Some lists want a letter. What it says is up to them.
    if (page?.startsWith("mailto:")) {
      composeTo(page, { ...metAt(message), subject: "unsubscribe", body: "unsubscribe" }, message.threadId);
      toast(t("said.unsubscribe.letter"), undefined, 10_000);
    } else if (page) void openUrl(page);
    else toast(spaced(t("said.unsubscribed", { name: senderOf(message) })));
  });
