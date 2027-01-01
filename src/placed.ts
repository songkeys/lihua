// Pictures in the text of a letter that goes out. Each is a file of its draft, which the text names: that is how one
// tells them from the files that go along beside it.
import type { DraftFile } from "./native";

/** Every file of the letters that were written on since the app runs. Undo has a picture back in its text, and a copy in another. */
const known = new Map<string, DraftFile>();
export const keep = (files: DraftFile[]) => files.forEach((file) => known.set(file.id, file));

/** What a picture goes by in the text: the file that it is, and how wide it is there. */
export const naming = (id: string, width: number) => `${id}?width=${width}`;
export function named(source: string) {
  const [id, width] = source.split("?width=");
  return { id, width: Number(width) || null, file: known.get(id) };
}

/** The files that stand in a text. */
export const shown = (body: string) => [...known.values()].filter(({ id }) => body.includes(id));

/** The files that go along beside it. */
export const attached = ({ body, files }: { body: string; files: DraftFile[] }) =>
  files.filter(({ id }) => !body.includes(id));
