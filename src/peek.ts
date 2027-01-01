// Looking into files without opening them, which Space does: into the one that the pointer is on, or once a letter has been
// read to its end, into the first that came with it.
import { platform, signal } from "nsh";
import { trying } from "../ui/Toast";
import { copyOf, openFile } from "./files";
import { type Attachment, engine, type Message } from "./native";
import { isPicture, look, type Place } from "./pictures";

/** Files that came together, the one of them that is meant, where that lies, and in which window. */
export type Files = { all: Attachment[]; at: number; window: string; place?: () => Promise<Place | undefined> };

/** Whether a file is shown as a picture: it is here, and its sender and its name both say that it is one. */
export const shows = (file: Attachment) => file.path !== null && file.mime.startsWith("image/") && isPicture(file);

/** What came with a letter and stands under it: the pictures first, then the rest by name. */
export function along(files: Attachment[]) {
  const all = files.filter((file) => !file.inline);
  return [...all.filter(shows), ...all.filter((file) => !shows(file))];
}

/** The systems that show files of most kinds by themselves. Elsewhere only the app does, and only pictures. */
export const quick = platform.os === "macos" || platform.os === "ios";
const legible = (file: Attachment) => quick || isPicture(file);

const under = signal<Files | null>(null, { equals: (a, b) => a?.all[a.at].id === b?.all[b.at].id });
/** Notes what the pointer was moved over. A file that only came under it as its letter was scrolled is not meant. */
export const point = (files: Files | null) => under.set(files && legible(files.all[files.at]) ? files : null);
/** Forgets a file that is gone. */
export const forget = ({ id }: Attachment) => under()?.all[under()!.at].id === id && under.set(null);
export const pointed = (window: string) => (under()?.window === window ? under() : null);

/** Where one begins who has read a letter to its end. */
export function firstOf({ attachments }: Message, window: string): Files | null {
  const all = along(attachments);
  const at = all.findIndex(legible);
  return at < 0 ? null : { all, at, window };
}

/** Shows a picture with all others that there are. Any other file is opened. */
export function view({ all, at, window, place }: Files) {
  const file = all[at];
  if (!isPicture(file)) return openFile(file);
  const pictures = all.filter(isPicture);
  const nowhere = () => Promise.resolve(undefined);
  look({
    all: pictures.map((from) => ({ from, about: from.name, place: (from === file && place) || nowhere })),
    at: pictures.indexOf(file),
    window,
  });
}

/** How often the panel of a Mac was asked for: a file that comes late is not for the one of another letter. */
let times = 0;

/** Shows what is in it. On a Mac this goes on through all the others by the arrows, and closes what it has opened. */
export function peek(files: Files) {
  if (platform.os !== "macos") return view(files);
  const { all, at, place } = files;
  return trying(async () => {
    const time = ++times;
    const names = all.map(({ name }) => name);
    const first = await copyOf(all[at]);
    const from = await place?.();
    let next = time === times ? await engine.look(names, at, first, from) : null;
    while (next !== null) {
      const wanted = all[next];
      const copy = await trying(() => copyOf(wanted));
      next = time === times ? await engine.lookOn(next, copy ?? null) : null;
    }
  });
}
