// The user's folders: which of them letters go into, and how one is made, renamed and deleted.
import type { ViewRef } from "nsh";
import { t } from "nsh/i18n";
import { panelFor } from "../ui/Panel";
import { confirm } from "../ui/confirm";
import { buttonFor, MORE, placeAt, sideOf } from "./later";
import { attempt, folder, go, inHand, inView, strange } from "./mail";
import { engine, type Thread } from "./native";

/** What is asked about folders, and what the question hangs from or stands beside in which window. */
export type Question = { window: string; by?: ViewRef; side: "right" | "bottom" | "left" } & (
  | { what: "file"; them: Thread[] }
  /** The letters go right into the new one, if there are any. */
  | { what: "make"; them?: Thread[] }
  | { what: "rename"; folder: string }
);
export const question = panelFor<Question>();

/** What such questions hang from besides letters: the button with the folders, and a folder's name. */
export const FOLDERS = "folders";
export const NAME = "name";

const held = (them: Thread[]) => buttonFor(them) === buttonFor(inHand());

/** Asks into which folder letters go. */
export function askFolder(them = inHand(), at?: string, window = "main") {
  if (!them.length || them.some(strange)) return;
  at ??= window !== "main" || held(them) ? MORE : them[0].id;
  question.set({ what: "file", them, window, by: placeAt(at, window), side: at === MORE ? sideOf() : "right" });
}

/** Asks what a new folder is called. */
export const askNew = () => question.set({ what: "make", window: "main", by: placeAt(FOLDERS), side: "right" });

/** Asks what the folder on show is called from now on. */
export const askName = () =>
  question.set({ what: "rename", folder: folder()!, window: "main", by: placeAt(NAME), side: "bottom" });

/** The accounts on show that have it. */
export const having = (name: string) => inView().filter(({ folders }) => folders.includes(name));

export const make = (account: string, name: string) => attempt(() => go("folder", engine.makeFolder(account, name)));

export const rename = (name: string, to: string) =>
  attempt(() => {
    for (const { id } of having(name)) to = engine.renameFolder(id, name, to);
    folder.set(to);
  });

/** Deletes the folder on show. What is in it stays, which has to be said if there is anything. */
export async function drop() {
  const name = folder()!;
  const them = having(name);
  if (them.some(({ id }) => engine.threads({ view: { folder: name }, account: id, limit: 1 }).length)) {
    const sure = confirm(t("folder.delete.title", { name }), t("folder.delete.note"), t("folder.delete.yes"));
    if (!(await sure)) return;
  }
  attempt(() => them.forEach(({ id }) => engine.dropFolder(id, name)));
}
