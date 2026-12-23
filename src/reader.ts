// What the reader can do with a message beside showing it.
import { openUrl, signal } from "nsh";
import { t } from "nsh/i18n";
import { complain, toast } from "../ui/Toast";
import { engine, type Message } from "./native";
import { nameOf } from "./text";

/** The message shown as its sender laid it out. */
export const original = signal<string | null>(null);

export function openOriginal(message: Message) {
  original.set(original() === message.id ? null : message.id);
}

export function openLink(url: string) {
  void openUrl(url);
}

export async function unsubscribe(message: Message) {
  try {
    const { page } = await engine.unsubscribe(message.id);
    if (page) openLink(page);
    else toast(t("said.unsubscribed", { name: nameOf(message.from) }));
  } catch (error) {
    complain((error as Error).message);
  }
}
