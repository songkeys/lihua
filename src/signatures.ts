// What the user ends their letters with.
import { type Signal, signal } from "nsh";
import { t } from "nsh/i18n";
import { complain } from "../ui/Toast";
import { editing, type Pad, place } from "./letters";
import { accountOf, attempt, signatures } from "./mail";
import { type Draft, engine, type Signature } from "./native";
import { keep, shown } from "./placed";

/** What one is called, since it has no name: what it says, or its picture where there are no words. */
export const titleOf = ({ line, files }: Signature) => line || files[0]?.name || t("picture");

/** Whether a letter gets one. An answer to an invitation has none, and one may be there already from another mail program. */
export const signs = ({ body, answer }: Pick<Draft, "body" | "answer">) => !answer && !/^(\\?-){2}\s*$/m.test(body);

/** What a letter ends with: what was picked for it, or what its account has. */
export const signatureOf = ({ accountId, signature }: Pick<Draft, "accountId" | "signature">) => {
  const id = signature ?? accountOf(accountId)?.signature;
  return signatures().find((one) => one.id === id);
};

/** One that is being written, in words or as HTML of the user's own. */
export type Edited = Pad & {
  /** `null` as long as it is new. */
  id: string | null;
  /** Whether it is HTML, and that. */
  html: Signal<boolean>;
  page: Signal<string>;
};
/** It is still there if the settings are closed meanwhile. */
export const edited = signal<Edited | null>(null);

/** How wide a picture is there at first, at most. */
const WIDEST = 200;
/** What its pictures may have together. The engine refuses more as well, in English. */
const LARGEST = 2 ** 20;

/** Has the user write a new one, or go on with one. */
export function rewrite(signature?: Signature) {
  const { id = null, body = "", html = false, files = [] } = signature ?? {};
  keep(files);
  const words = html ? "" : body;
  const one: Edited = {
    id,
    editor: editing(words),
    body: signal(words),
    html: signal(html),
    page: signal(html ? body : ""),
    take: async (copies) => {
      const there = (await Promise.all(copies)).filter((copy) => copy !== undefined);
      const pictures = there.filter(({ picture }) => picture);
      keep(pictures);
      if (pictures.length) place(one, pictures, WIDEST);
      if (pictures.length < there.length) complain(t("signature.pictures"));
    },
  };
  edited.set(one);
}

/** What it says by now. Markdown has no empty lines, so there is a hard space in each. */
export const said = ({ html, page, body }: Edited) =>
  (html() ? page() : body().replace(/\n\n(?=\n\n)/g, "\n\n\u00a0")).trim();

/** Keeps it as it is now. */
export function finish(one: Edited) {
  const body = said(one);
  const files = shown(body);
  // What is written into a page takes a third more there.
  const size = files.reduce((sum, file) => sum + (file.size ?? 0), (body.length * 3) / 4);
  if (size > LARGEST) return complain(t("signature.large"));
  if (attempt(() => engine.signWith(one.id, { body, html: one.html(), files }))) edited.set(null);
}
