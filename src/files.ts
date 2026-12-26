// What leaves the app for the rest of the machine: codes and files.
import { Clipboard, platform } from "nsh";
import type { RichEditorPastedFiles } from "nsh/base";
import { FileDialog, type MenuItem, openPath, revealPath } from "nsh/desktop";
import { t } from "nsh/i18n";
import { exists, mkdir, stat, writeFile } from "fs/promises";
import { basename } from "path";
import { fileURLToPath } from "url";
import { meanwhile, toast, trying } from "../ui/Toast";
import { fill, type Letter } from "./letters";
import { following } from "./mail";
import { type Attachment, type DraftFile, engine, type Message } from "./native";

export function copyCode(code: string) {
  void Clipboard.writeText(code);
  toast(t("said.copied", { code }), undefined, 2500);
}

type File = Pick<DraftFile, "id" | "name">;

/** Waits for work on a file, which may have to come from the server first. */
const fetching = <T>({ name }: File, work: Promise<T>) => meanwhile(t("file.fetching", { name }), work);

/** Opens a copy, so that nothing done to it changes the letter. */
export const openFile = (file: File) =>
  trying(async () => {
    const copy = `${process.cacheDir}/opened/${file.id}/${file.name}`;
    if (!(await exists(copy))) await fetching(file, engine.saveFile(file.id, copy));
    await openPath(copy);
  });

/** Opens a picture that stands in a letter, by the address it is shown from. */
export function openPicture(message: Message, url: string) {
  const file = url.startsWith("file:") && message.attachments.find(({ path }) => path === fileURLToPath(url));
  if (file) void openFile(file);
}

export const saveFile = (file: File) =>
  trying(async () => {
    const to = await FileDialog.saveFile({ fileName: file.name });
    if (to) await fetching(file, engine.saveFile(file.id, to));
  });

const revealFile = (file: File) => trying(async () => revealPath(await fetching(file, engine.file(file.id))));

/** The pictures of a letter that are not on this computer yet. */
export const missingPictures = ({ held, attachments }: Message) =>
  held === "whole"
    ? attachments.filter(({ inline, mime, path }) => !path && (inline || mime.startsWith("image/")))
    : [];

/** What a Lihua server takes, which few mail services exceed. The engine refuses more as well, in English. */
const LARGEST = 50 * 2 ** 20;

/** A letter gets a copy of a file, and a folder is no file. */
async function copied(path: string) {
  const name = basename(path);
  const there = await stat(path).catch(() => null);
  if (!there) throw new Error(t("file.lost", { name }));
  if (there.isDirectory()) throw new Error(t("file.folder", { name }));
  if (following() && there.size > LARGEST) throw new Error(t("file.tooLarge", { name }));
  return engine.attach(path).catch(() => {
    throw new Error(t("file.unreadable", { name }));
  });
}

/** Puts files in a letter. One that cannot be had keeps none of the others away. */
const add = (letter: Letter, paths: string[]) =>
  fill(
    letter,
    paths.map((path) => trying(() => copied(path))),
  );

/** Asks for files and puts them in a letter, which is written on while they come. */
export async function attach(letter: Letter) {
  const paths = await FileDialog.openFiles();
  letter.editor.focus();
  return add(letter, paths);
}

export const attachDropped = (letter: Letter, drop: { uris: string[] }) =>
  add(
    letter,
    drop.uris.filter((uri) => uri.startsWith("file://")).map((uri) => fileURLToPath(uri)),
  );

/** Files copied elsewhere, and pictures that are only on the clipboard. */
export async function attachPasted(letter: Letter, paste: RichEditorPastedFiles) {
  if (paste.uris.length) return attachDropped(letter, paste);
  const paths = paste.files.map(async ({ name, data }, i) => {
    const folder = `${process.cacheDir}/pasted/${Date.now()}-${i}`;
    await mkdir(folder, { recursive: true });
    await writeFile(`${folder}/${name}`, data);
    return `${folder}/${name}`;
  });
  return add(letter, await Promise.all(paths));
}

export const attachmentItems = (file: Attachment): MenuItem[] => [
  { label: t("file.open"), onSelect: () => void openFile(file) },
  { label: t("file.save"), onSelect: () => void saveFile(file) },
  {
    label: t(platform.os === "macos" ? "file.reveal" : "file.reveal.elsewhere"),
    onSelect: () => void revealFile(file),
  },
];
