// What the reader can do with a message beside showing it.
import { openUrl, signal } from "nsh";
import type { Message } from "./native";

/** The message shown as its sender laid it out. */
export const original = signal<string | null>(null);

export function openOriginal(message: Message) {
  original.set(original() === message.id ? null : message.id);
}

export function openLink(url: string) {
  void openUrl(url);
}

export function unsubscribe(message: Message) {
  if (message.unsubscribe?.url) openLink(message.unsubscribe.url);
}
