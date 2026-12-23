// What the reader can do with a message beside showing it.
import { openUrl, signal } from "nsh";
import { t } from "nsh/i18n";
import { complain, toast } from "../ui/Toast";
import { composeTo } from "./letters";
import { engine, type Message } from "./native";
import { nameOf } from "./text";

/** The message shown as its sender laid it out. */
export const original = signal<string | null>(null);

export function openOriginal(message: Message) {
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
    else toast(t("said.unsubscribed", { name: nameOf(message.from) }));
  } catch (error) {
    complain((error as Error).message);
  }
}
