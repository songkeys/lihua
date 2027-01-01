// What leaves the app for the rest of the machine: codes and files.
import { announce, Clipboard, type PickedFile, type PickedImage, Picker, platform, signal } from "nsh";
import { type RichEditorPastedFiles, setTextSelection } from "nsh/base";
import { FileDialog, openPath, revealPath } from "nsh/desktop";
import { t } from "nsh/i18n";
import { exists, mkdir, stat, writeFile } from "fs/promises";
import { basename } from "path";
import { fileURLToPath } from "url";
import { keys } from "../ui/Key";
import { type Item, type Items, spot } from "../ui/Menu";
import { meanwhile, trying } from "../ui/Toast";
import { touch } from "../ui/touch";
import { fill, type Letter } from "./letters";
import { following } from "./mail";
import { type Attachment, type DraftFile, engine, type Message } from "./native";

/** For a button that copies something and says so itself, since that is where the user looks: for a moment it is `copied`. */
export function copying(text: () => string) {
  // Not only that, but what: a row of the list may stand for another letter by then.
  const last = signal<string | null>(null);
  let over: ReturnType<typeof setTimeout> | undefined;
  const copy = () => {
    last.set(text());
    void Clipboard.writeText(text());
    announce(t("said.copied.quietly"));
    clearTimeout(over);
    over = setTimeout(() => last.set(null), 2000);
  };
  return { copied: () => last() === text(), copy };
}

export type File = Pick<DraftFile, "id" | "name">;

/** Waits for work on a file, which may have to come from the server first. */
const fetching = <T>({ name }: File, work: Promise<T>) => meanwhile(t("file.fetching", { name }), work);

/** A copy of it under its own name, so that nothing done to it changes the letter. */
export async function copyOf(file: File) {
  const copy = `${process.cacheDir}/opened/${file.id}/${file.name}`;
  if (!(await exists(copy))) await fetching(file, engine.saveFile(file.id, copy));
  return copy;
}

export const openFile = (file: File) =>
  trying(async () => {
    const copy = await copyOf(file);
    await (touch ? engine.show(copy) : openPath(copy));
  });

export const saveFile = (file: File) =>
  trying(async () => {
    if (touch) return engine.keep(await copyOf(file));
    const to = await FileDialog.saveFile({ fileName: file.name });
    if (to) await fetching(file, engine.saveFile(file.id, to));
  });

/** Lets the user of a phone hand a file on. On a tablet that comes up at `from`, or where the last menu was asked for. */
export const shareFile = (file: File, from = spot) =>
  trying(async () => {
    const copy = await copyOf(file);
    const { Share } = await import("nsh-extra");
    await Share.show({ files: [copy], anchor: from });
  });

/** An iPhone asks where a file is to be kept in the same sheet that also sends it on. */
export const saves = platform.os !== "ios";

/** Shows a file where this computer has it. */
export const revealItem = (file: File): Item => ({
  label: t(platform.os === "macos" ? "file.reveal" : "file.reveal.elsewhere"),
  icon: "folder",
  onSelect: () => void trying(async () => revealPath(await fetching(file, engine.file(file.id)))),
});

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

/** Puts files in a letter, pictures `intoText` if they are to go there. One that cannot be had keeps none of the others away. */
const add = (letter: Letter, paths: (string | Promise<string>)[], intoText = false) =>
  fill(
    letter,
    paths.map((path) => trying(async () => copied(await path))),
    intoText,
  );

/** Asks for files and puts them in a letter, which is written on while they come. */
export async function attach(letter: Letter) {
  const paths = await FileDialog.openFiles();
  letter.editor.focus();
  return add(letter, paths);
}

/** Writes down what has no file of its own yet. */
async function written(name: string, data: Uint8Array) {
  const folder = `${process.cacheDir}/pasted/${crypto.randomUUID()}`;
  await mkdir(folder, { recursive: true });
  await writeFile(`${folder}/${name}`, data);
  return `${folder}/${name}`;
}

/** A phone hands over what is in a file, unless that is too much. So does a web page that a picture is dragged out of. */
async function handed(picked: PickedFile | PickedImage) {
  const { file } = picked;
  if (file) return written(file.name, new Uint8Array(await file.arrayBuffer()));
  throw new Error(t("file.tooLarge", { name: (picked as PickedFile).name }));
}

/** The paths of files on this computer. */
const pathsOf = (uris: string[]) => uris.filter((uri) => uri.startsWith("file://")).map((uri) => fileURLToPath(uri));

/** What somebody lets go over a letter. What is no file of this computer comes with what is in it. */
export type Drop = { uris: string[]; files: PickedFile[] };

export function attachDropped(letter: Letter, { uris, files }: Drop, intoText = false) {
  if (intoText) letter.editor.focus();
  return add(letter, [...pathsOf(uris), ...files.map(handed)], intoText);
}

/** Files copied elsewhere, and pictures that are only on the clipboard. Those go where the cursor is. */
export function attachPasted(letter: Letter, { uris, files }: RichEditorPastedFiles) {
  letter.editor.focus();
  return add(letter, uris.length ? pathsOf(uris) : files.map(({ name, data }) => written(name, data)), true);
}

/** Asks for pictures and puts them where the cursor is, after what is selected. */
export const insertPictures = (letter: Letter) =>
  trying(async () => {
    const { editor } = letter;
    // Those that few mail programs show, such as the photos of an iPhone, come as JPEG.
    const picked = await Picker.pickImages({ multiple: true });
    editor.focus();
    if (!picked.length) return;
    const { anchor = 0, head = anchor + 1 } = editor.selection;
    editor.run(setTextSelection(Math.max(anchor, head)));
    await add(letter, picked.map(handed), true);
  });

/** A phone keeps photos apart from files. */
export function attachItems(letter: Letter): Items {
  const from = (pick: () => Promise<(PickedFile | PickedImage)[]>) => () =>
    void trying(async () => {
      const picked = await pick();
      letter.editor.focus();
      await add(letter, picked.map(handed));
    });
  const files = { multiple: true, maxSize: LARGEST };
  return [
    [
      { label: t("file.photos"), icon: "image", onSelect: from(() => Picker.pickImages({ multiple: true })) },
      { label: t("file.files"), icon: "folder", onSelect: from(() => Picker.pickFiles(files)) },
    ],
  ];
}

export const attachmentItems = (file: Attachment, peek: () => void): Items => [
  [
    // A phone does that when it opens one.
    ...(platform.os === "macos"
      ? [{ label: t("file.look"), icon: "eye", aside: keys("space"), onSelect: peek } as const]
      : []),
    { label: t("file.open"), icon: touch ? "file" : "external-link", onSelect: () => void openFile(file) },
    ...(saves ? [{ label: t("file.save"), icon: "download", onSelect: () => void saveFile(file) } as const] : []),
    ...(touch
      ? [{ label: t("file.share"), icon: "share", onSelect: () => void shareFile(file) } as const]
      : [revealItem(file)]),
  ],
];
