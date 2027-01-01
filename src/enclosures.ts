// Files by the conversation they are in, or by the person they went to or came from, for whoever remembers one of these and
// not the letter.
import { t } from "nsh/i18n";
import { type Asked, panelFor } from "../ui/Panel";
import { complain } from "../ui/Toast";
import { placeAt } from "./later";
import { type Open, reveal, showing, type Spot, turnWithin } from "./mail";
import type { Enclosure, Person } from "./native";
import { along } from "./peek";
import { showMain } from "./windows";

/** The files that one is looked for among: those of a conversation, or those that went between the user and somebody. */
export type Finding = Asked & { files: Enclosure[]; person?: Person };
export const finding = panelFor<Finding>();

/** What the files of a conversation hang from. */
export const FILES = "files";

/** All that came and went in a conversation, newest first. Where there is only one letter, they are right under it. */
export const filesOf = ({ thread, messages }: Open): Enclosure[] =>
  messages.length < 2
    ? []
    : messages.toReversed().flatMap(({ attachments, from, outgoing, date }) =>
        along(attachments).map((file) => ({
          ...file,
          threadId: thread.id,
          subject: thread.subject,
          from,
          outgoing,
          date,
        })),
      );

/** Lists the files of the conversation that is open there. */
export const askFiles = (at: Spot) =>
  finding.set({ files: filesOf(at.open()!), window: at.window, by: placeAt(FILES, at.window), side: "bottom" });

/** Turns to the letter that a file belongs to: in this window if its conversation is open there, or else in the main one. */
export function turnToLetter({ threadId, messageId }: Enclosure, window: string) {
  const here = showing(threadId).find((at) => at.window === window);
  if (here) return turnWithin(here, messageId);
  showMain();
  try {
    reveal(threadId, messageId);
  } catch {
    complain(t("link.gone"));
  }
}
