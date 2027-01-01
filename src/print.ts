// Letters on paper, or in a PDF: every system makes one of those from where it prints.
import { platform, signal } from "nsh";
import { t } from "nsh/i18n";
import { type Item, menuAt } from "../ui/Menu";
import { meanwhile, trying } from "../ui/Toast";
import { missingPictures } from "./files";
import { MORE, placeAt } from "./later";
import { inHand, others, type Spot } from "./mail";
import { time } from "./meetings";
import { engine, type Leaf, type Message, type Person } from "./native";
import { placeOf } from "./pictures";
import { laidOut, pictured, unfolded } from "./reader";
import { keyOf } from "./shortcuts";
import { fullDate, fullDay, human, listed, nameOf, size, written } from "./text";

/** A page that is printed from a window, for the systems that only print one which lies in one. It says when it `asks` how. */
export type Printed = { id: string; page: string; title: string; window: string; asks: () => void };
/** One on Windows goes on printing while the next one asks. Linux says nothing of one that was cancelled, so there the next one takes its place. */
export const printing = signal<Printed[]>([]);
/** How many there were. */
let times = 0;

/** Somebody with the address, which nobody can look up on paper. */
const known = ({ name, address }: Person) => (name ? `${name} <${address}>` : address);

/** A letter the way one sees it, for whoever reads it on another day and in another place. */
function leaf(message: Message, title: string, window: string): Leaf {
  const { id, from, date, kind, subject, outgoing } = message;
  const meeting = outgoing ? null : message.meeting;
  const facts = (["to", "cc", "bcc"] as const)
    .filter((way) => message[way].length)
    .map((way) => t(`print.${way}`, { names: listed(message[way].map(known)) }));
  if (meeting) facts.push(t("print.when", { time: time(meeting, false, fullDay) }));
  if (meeting?.place) facts.push(t("print.where", { place: meeting.place }));
  const files = message.attachments.filter(({ inline }) => !inline);
  const named = files.map((file) => (file.size ? `${file.name} (${size(file.size)})` : file.name));
  return {
    message: id,
    name: nameOf(from),
    address: from.address,
    date: fullDate(date),
    about: subject !== title && message.ownSubject ? subject : null,
    facts,
    files: named.length ? t("print.files", { files: listed(named) }) : null,
    shows: laidOut(message) ? "page" : meeting?.form ? "notes" : unfolded.has(window + id) ? "all" : "words",
    typed: human(kind) && !meeting?.form,
    pictures: pictured(message),
  };
}

/** Has the system print letters of a conversation that lies open, in this order. This is over once it asks how. */
export function print(at: Spot, letters: Message[]) {
  const { thread } = at.open()!;
  const now = () => {
    const { messages } = engine.thread(thread.id);
    return letters.flatMap(({ id }) => messages.find((message) => message.id === id) ?? []);
  };
  const work = async () => {
    const lacking = letters.filter(({ held }) => held !== "whole");
    if (lacking.length) await engine.download(lacking.map(({ id }) => id));
    const pictures = now()
      .flatMap(missingPictures)
      .filter(({ inline }) => inline);
    // What they are called stands in the place of those that do not come.
    if (pictures.length) await engine.fetchFiles(pictures.map(({ id }) => id)).catch(() => {});
    const all = now();
    const title = (all.length === 1 && all[0].ownSubject ? all[0] : thread).subject || t("draft.untitled");
    const { window } = at;
    const page = engine.paper({ lang: written(), title, letters: all.map((message) => leaf(message, title, window)) });
    if (platform.os === "windows" || platform.os === "linux")
      await new Promise<void>((asks) => {
        const before = platform.os === "windows" ? printing() : [];
        printing.set([...before, { id: `print-${++times}`, page, title, window, asks }]);
      });
    else await engine.print(page, title, await placeOf(placeAt(MORE, window)));
  };
  return trying(() => meanwhile(t("print.coming"), work()));
}

/** What prints the conversation that lies open there, or only its main letter if there are several. */
export function printItems(at: Spot): Item[] {
  const open = at.open();
  if (!open || inHand(at).length !== 1) return [];
  const item = { label: t("print…"), icon: "printer", shortcut: keyOf("print") } as const;
  const one = () => print(at, [open.main]);
  const all = [open.main, ...others(open)];
  if (all.length === 1) return [{ ...item, onSelect: one }];
  const which: Item[] = [
    { label: t("print.one"), icon: "mail", onSelect: one },
    { label: t("print.all", { count: all.length }), icon: "mails", onSelect: () => print(at, all) },
  ];
  return [{ ...item, leads: () => [which], onSelect: () => void ask(at, which) }];
}

/** Asks which of them, under the button that has the rest of what can be done. */
async function ask(at: Spot, which: Item[]) {
  const button = await placeOf(placeAt(MORE, at.window));
  if (button) menuAt({ x: button.x, y: button.y + button.height }, [which], at.window);
}

export const askPrint = (at: Spot) => printItems(at)[0]?.onSelect!();
