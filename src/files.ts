// What leaves the app for the rest of the machine: codes and files.
import { Clipboard, type Signal } from "nsh";
import { FileDialog, type MenuItem, openPath, revealPath } from "nsh/desktop";
import { t } from "nsh/i18n";
import { readFile, stat, writeFile } from "fs/promises";
import { complain, toast } from "../ui/Toast";
import type { Attachment, DraftFile } from "./native";

export function copyCode(code: string) {
  void Clipboard.writeText(code);
  toast(t("said.copied", { code }), undefined, 2500);
}

export async function openFile(file: Attachment) {
  if (!file.path) return complain(t("file.missing"));
  try {
    await openPath(file.path);
  } catch (error) {
    complain((error as Error).message);
  }
}

async function saveFile(file: Attachment) {
  const to = await FileDialog.saveFile({ fileName: file.name });
  if (!to || !file.path) return;
  try {
    await writeFile(to, await readFile(file.path));
  } catch (error) {
    complain((error as Error).message);
  }
}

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
    drop.uris.filter((uri) => uri.startsWith("file://")).map((uri) => decodeURIComponent(uri.slice(7))),
  );

export const attachmentItems = (file: Attachment): MenuItem[] => [
  { label: t("file.open"), onSelect: () => void openFile(file) },
  { label: t("file.save"), disabled: !file.path, onSelect: () => void saveFile(file) },
  { label: t("file.reveal"), disabled: !file.path, onSelect: () => void revealPath(file.path!) },
];
