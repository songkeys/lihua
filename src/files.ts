// What leaves the app for the rest of the machine: codes and files.
import { Clipboard } from "nsh";
import { FileDialog, type MenuItem, openPath, revealPath } from "nsh/desktop";
import { t } from "nsh/i18n";
import { readFile, writeFile } from "fs/promises";
import { complain, toast } from "../ui/Toast";
import type { Attachment } from "./native";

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

export const attachmentItems = (file: Attachment): MenuItem[] => [
  { label: t("file.open"), onSelect: () => void openFile(file) },
  { label: t("file.save"), disabled: !file.path, onSelect: () => void saveFile(file) },
  { label: t("file.reveal"), disabled: !file.path, onSelect: () => void revealPath(file.path!) },
];
