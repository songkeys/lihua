// What leaves the app for the rest of the machine: codes and files.
import { Clipboard, type Signal } from "nsh";
import type { RichEditorPastedFiles } from "nsh/base";
import { FileDialog, type MenuItem, openPath, revealPath } from "nsh/desktop";
import { t } from "nsh/i18n";
import { exists, mkdir, stat, writeFile } from "fs/promises";
import { fileURLToPath } from "url";
import { complain, toast } from "../ui/Toast";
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

export const openFile = (path: string) => attempt(() => openPath(path));

/** Opens a copy, so that nothing done to it changes the letter. */
export function openAttachment(file: Attachment) {
  if (!file.path) return complain(t("file.missing"));
  const copy = `${process.cacheDir}/opened/${file.id}/${file.name}`;
  void attempt(async () => {
    if (!(await exists(copy))) engine.saveFile(file.id, copy);
    await openPath(copy);
  });
}

/** Opens a picture that stands in a letter, by the address it is shown from. */
export function openPicture(message: Message, url: string) {
  const file = url.startsWith("file:") && message.attachments.find(({ path }) => path === fileURLToPath(url));
  if (file) openAttachment(file);
}

const saveFile = (file: Attachment) =>
  attempt(async () => {
    const to = await FileDialog.saveFile({ fileName: file.name });
    if (to) engine.saveFile(file.id, to);
  });

const named = async (path: string): Promise<DraftFile> => ({
  path,
  name: path.split("/").at(-1)!,
  size: (await stat(path)).size,
});

async function add(files: Signal<DraftFile[]>, paths: string[]) {
  const chosen = await Promise.all(paths.map(named));
  const there = new Set(files().map((file) => file.path));
  files.set([...files(), ...chosen.filter((file) => !there.has(file.path))]);
}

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
  { label: t("file.open"), onSelect: () => openAttachment(file) },
  { label: t("file.save"), disabled: !file.path, onSelect: () => void saveFile(file) },
  { label: t("file.reveal"), disabled: !file.path, onSelect: () => void revealPath(file.path!) },
];
