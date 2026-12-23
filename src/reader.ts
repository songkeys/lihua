// What the reader can do with a message beside showing it.
import { openUrl, signal } from "nsh";
import { t } from "nsh/i18n";
import { complain, toast } from "../ui/Toast";
import { composeTo } from "./letters";
import { settings } from "./mail";
import { engine, type Message } from "./native";
import { nameOf, spaced } from "./text";

/** The message shown as its sender laid it out, and whether its pictures may come from the sender's server. */
export const original = signal<string | null>(null);
export const pictures = signal(false);

export function openOriginal(message: Message, load = settings().remoteImages) {
  pictures.set(load);
  original.set(original() === message.id ? null : message.id);
}

export function openLink(url: string) {
  if (url.startsWith("mailto:")) composeTo(url);
  else void openUrl(url);
}

export async function unsubscribe(message: Message) {
  try {
    const { page } = await engine.unsubscribe(message.id);
    // Some lists want a letter, from the address they write to. What it says is up to them.
    if (page?.startsWith("mailto:"))
      composeTo(page, { accountId: message.accountId, subject: "unsubscribe", body: "unsubscribe" });
    else if (page) openLink(page);
    else toast(spaced(t("said.unsubscribed", { name: nameOf(message.from) })));
  } catch (error) {
    complain((error as Error).message);
  }
}
