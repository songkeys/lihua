// Pictures in letters: each can be taken out to look at it, copied and kept.
import { Clipboard, computed, Image, linkedSignal, OffscreenCanvas, platform, type ViewRef } from "nsh";
import type { MenuItem } from "nsh/desktop";
import { t } from "nsh/i18n";
import { readFile } from "fs/promises";
import { fileURLToPath, pathToFileURL } from "url";
import { toast, trying } from "../ui/Toast";
import { type File, openFile, revealFile, saveFile } from "./files";
import { onDesk } from "./letters";
import { conversation, page, query } from "./mail";
import { engine, type Message } from "./native";

/** Where something lies in the window. */
export type Place = { x: number; y: number; width: number; height: number };

/** A picture in a letter. */
export type Picture = {
  /** The file that came with the letter, or the address that its page has it from. */
  from: File | string;
  /** What is to be seen on it, as far as its sender says. */
  about?: string;
  /** Where it lies in its letter now. */
  place: () => Promise<Place | undefined>;
};

/** The pictures that lie together in a letter, and the first one that is looked at. */
export type Look = { all: Picture[]; at: number };

/** What is under a picture that is looked at. When that is no longer there, nor is the picture. */
const under = computed(() => [page(), query() === null, conversation()?.thread.id, onDesk()?.id].join());
/** What is looked at, until it is back in its letter. */
export const looking = linkedSignal<Look | null>(() => (under(), null));
const leaving = linkedSignal(() => (looking(), false));
/** Whether a picture is out of its letter, and not on its way back. */
export const taken = () => looking() !== null && !leaving();

export const look = (all: Picture[], at: number) => looking.set({ all, at });
export const putBack = () => leaving.set(true);

export async function placeOf(view: ViewRef | undefined): Promise<Place | undefined> {
  const there = await view?.measure();
  return there ? { ...there.pagePosition, ...there.bounds.size } : undefined;
}

/** What a file is opened with goes by its name. */
export const isPicture = ({ name }: File) => /\.(png|jpe?g|gif|webp|hei[cf]|avif|bmp|tiff?)$/i.test(name);

/** The file of a letter that is shown from an address on this computer. */
export const fileAt = ({ attachments }: Message, address: string) =>
  attachments.find(({ path }) => address.startsWith("file:") && path === fileURLToPath(address));

const coming = new Map<string, Promise<File>>();

/**
 * The file of a picture. One from the web is fetched, which tells its sender nothing new: the page had it from there. The
 * engine keeps it for a while.
 */
export async function fileOf({ from }: Picture) {
  if (typeof from !== "string") return from;
  const there = coming.get(from);
  if (there) return there;
  const file = engine.fetchPicture(from).finally(() => coming.delete(from));
  coming.set(from, file);
  return file;
}

/** Where a picture can be shown from. */
export const shownFrom = async (picture: Picture) => {
  const { id } = await fileOf(picture);
  return pathToFileURL(await engine.file(id)).href;
};

const base64 = (file: Uint8Array) => Buffer.from(file).toString("base64");
/** What every program can read, by how it begins in base 64. */
const usual = { iVBORw: "image/png", "/9j/": "image/jpeg", R0lGOD: "image/gif" };

/** Puts a picture on the clipboard, as a PNG if it is of a kind that some programs cannot read. */
async function clip(address: string) {
  const file = base64(await readFile(fileURLToPath(address)));
  const kind = Object.entries(usual).find(([begins]) => file.startsWith(begins))?.[1];
  if (kind) return Clipboard.writeImage(`data:${kind};base64,${file}`);
  const { width, height } = await Image.getSize(address);
  const canvas = new OffscreenCanvas(width, height);
  canvas.getContext("2d").drawImage(address, 0, 0, width, height);
  const png = await canvas.convertToBlob({ scale: 1 });
  await Clipboard.writeImage(`data:image/png;base64,${base64(new Uint8Array(await png.arrayBuffer()))}`);
}

/** Says whether it worked. */
export const copyPicture = (picture: Picture) =>
  trying(async () => {
    await clip(await shownFrom(picture));
    return true;
  });
export const savePicture = (picture: Picture) => trying(async () => saveFile(await fileOf(picture)));
export const openPicture = (picture: Picture) => trying(async () => openFile(await fileOf(picture)));

export function pictureItems(picture: Picture, view?: () => void): MenuItem[] {
  const { from } = picture;
  const copy = async () => (await copyPicture(picture)) && toast(t("said.copied.quietly"), undefined, 2500);
  return [
    ...(view ? [{ label: t("picture.view"), symbol: "photo", onSelect: view }] : []),
    { label: t("picture.copy"), symbol: "doc.on.doc", onSelect: () => void copy() },
    { label: t("picture.save"), symbol: "square.and.arrow.down", onSelect: () => void savePicture(picture) },
    ...(typeof from === "string"
      ? []
      : [
          {
            label: t(platform.os === "macos" ? "file.reveal" : "file.reveal.elsewhere"),
            symbol: "folder",
            onSelect: () => void revealFile(from),
          },
        ]),
    { label: t("picture.open"), symbol: "arrow.up.forward.app", onSelect: () => void openPicture(picture) },
  ];
}
