// What leaves the app for the rest of the machine: codes and files.
import { Clipboard, type Signal } from "nsh";
import type { RichEditorPastedFiles } from "nsh/base";
import { FileDialog, type MenuItem, openPath, revealPath } from "nsh/desktop";
import { t } from "nsh/i18n";
import { exists, mkdir, writeFile } from "fs/promises";
import { fileURLToPath } from "url";
import { complain, meanwhile, toast } from "../ui/Toast";
import { type Attachment, type DraftFile, engine, type Message } from "./native";

export function copyCode(code: string) {
  void Clipboard.writeText(code);
  toast(t("said.copied", { code }), undefined, 2500);
}

async function attempt(work: () => Promise<unknown>) {
  try {
    await work();
  } catch (error) {
    complain((error as Error).message);
  }
}

type File = Pick<DraftFile, "id" | "name">;

/** Waits for work on a file, which may have to come from the server first. */
const fetching = <T>({ name }: File, work: Promise<T>) => meanwhile(t("file.fetching", { name }), work);

/** Opens a copy, so that nothing done to it changes the letter. */
export const openFile = (file: File) =>
  attempt(async () => {
    const copy = `${process.cacheDir}/opened/${file.id}/${file.name}`;
    if (!(await exists(copy))) await fetching(file, engine.saveFile(file.id, copy));
    await openPath(copy);
  });

/** Opens a picture that stands in a letter, by the address it is shown from. */
export function openPicture(message: Message, url: string) {
  const file = url.startsWith("file:") && message.attachments.find(({ path }) => path === fileURLToPath(url));
  if (file) void openFile(file);
}

const saveFile = (file: File) =>
  attempt(async () => {
    const to = await FileDialog.saveFile({ fileName: file.name });
    if (to) await fetching(file, engine.saveFile(file.id, to));
  });

const revealFile = (file: File) => attempt(async () => revealPath(await fetching(file, engine.file(file.id))));

/** The pictures of a letter that are not on this computer yet. */
export const missingPictures = ({ held, attachments }: Message) =>
  held === "whole" ? attachments.filter(({ inline, mime, path }) => !path && (inline || mime.startsWith("image/"))) : [];

const add = (files: Signal<DraftFile[]>, paths: string[]) =>
  attempt(async () => {
    const chosen = await Promise.all(paths.map(engine.attach));
    files.set([...files(), ...chosen]);
  });

/** Asks for files and puts them in a letter. */
export const attach = async (files: Signal<DraftFile[]>) => add(files, await FileDialog.openFiles());

export const attachDropped = (files: Signal<DraftFile[]>, drop: { uris: string[] }) =>
  add(
    files,
    drop.uris.filter((uri) => uri.startsWith("file://")).map((uri) => fileURLToPath(uri)),
  );

/** Files copied elsewhere, and pictures that are only on the clipboard. */
export async function attachPasted(files: Signal<DraftFile[]>, paste: RichEditorPastedFiles) {
  if (paste.uris.length) return attachDropped(files, paste);
  const paths = paste.files.map(async ({ name, data }, i) => {
    const folder = `${process.cacheDir}/pasted/${Date.now()}-${i}`;
    await mkdir(folder, { recursive: true });
    await writeFile(`${folder}/${name}`, data);
    return `${folder}/${name}`;
  });
  return add(files, await Promise.all(paths));
}

export const attachmentItems = (file: Attachment): MenuItem[] => [
  { label: t("file.open"), onSelect: () => void openFile(file) },
  { label: t("file.save"), onSelect: () => void saveFile(file) },
  { label: t("file.reveal"), onSelect: () => void revealFile(file) },
];
