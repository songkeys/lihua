// Finds words in letters, and tells every place that has them.
import { signal } from "nsh";
import { TextView } from "nsh/base";
import type { Message } from "./native";

/** What the engine marks as small print. */
export const asides = [{ name: "aside", tag: "aside" }];

/** What letters say that are shown as their senders laid them out: each page tells that itself. */
export const printed = signal<ReadonlyMap<string, string>>(new Map());

/** What a letter says by itself, or what it has `quoted` under that. */
type Said = { message: string; quoted: boolean; text: string };

/** A place in that where the words are. */
export type Match = Said & { id: string; start: number; end: number };

const textOf = (html: string) => TextView.plainText(TextView.parseHtml(html, asides));

/**
 * What one can read in the letters of a conversation, of which the main one comes first. What they quote are the letters
 * before them, so that only says something new in the oldest.
 */
export function saidIn(letters: Message[]): Said[] {
  const oldest = Math.min(...letters.map(({ date }) => date));
  return letters.flatMap(({ id, date, html, history, meeting, outgoing }, at): Said[] => {
    const page = printed().get(id);
    if (page !== undefined) return [{ message: id, quoted: false, text: page }];
    // The form of a calendar lies folded away under what it says.
    if (!at && !outgoing && meeting?.form) return [{ message: id, quoted: false, text: textOf(meeting.notes) }];
    const quotes = date === oldest && history ? [{ message: id, quoted: true, text: textOf(history) }] : [];
    return [{ message: id, quoted: false, text: textOf(html) }, ...quotes];
  });
}

/** Letters without their accents and quotes as one types them, each in its place. */
const typed = (text: string) =>
  text
    .replace(/[À-ɏḀ-ỿ]/g, (letter) => letter.normalize("NFD")[0])
    .replace(/[‘’]/g, "'")
    .replace(/[“”]/g, '"');

/** How much of its paragraph shows before and after a place: about two lines of the list. */
const BEFORE = 32;
const AFTER = 120;

/** A piece of a text, without what is only half a sign at its ends, as of an emoji. */
const snip = (text: string, from: number, to: number) => text.slice(from, to).replace(/^\p{Cs}|\p{Cs}$/gu, "");

/** What is there, and what stands before and after it. */
export function around({ text, start, end }: Match) {
  const near = snip(text, Math.max(0, start - BEFORE), start);
  const above = near.lastIndexOf("\n\n");
  const cut = above < 0 && start > BEFORE;
  // Half a word says nothing.
  const before = cut
    ? `…${near.replace(/^[\p{Script=Latin}\d]+/u, "").trimStart()}`
    : near.slice(above < 0 ? 0 : above + 2);
  const [after] = snip(text, end, end + AFTER).split("\n\n");
  return [before, text.slice(start, end), after].map((part) => part.replace(/\s+/g, " "));
}

/** Every place that has these words one after the other, whatever breaks the line between them. */
export function matchesIn(said: Said[], words: string): Match[] {
  const pieces = typed(words)
    .trim()
    .split(/\s+/)
    .map((piece) => piece.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  if (!pieces[0]) return [];
  const sought = new RegExp(pieces.join("\\s+"), "giu");
  return said.flatMap((one) =>
    [...typed(one.text).matchAll(sought)].map(({ index: start, 0: { length } }, nth) => ({
      ...one,
      id: `${one.message} ${one.quoted} ${nth}`,
      start,
      end: start + length,
    })),
  );
}
