// Every conversation has a link, which the user can keep with their notes, and which assistants give along with what
// they say. Many of those only open pages, so it is one: that of the server, which hands it on to the app and hears
// nothing of what is behind the #.
import { signal, UrlScheme } from "nsh";
import { t } from "nsh/i18n";
import { complain, trying } from "../ui/Toast";
import { answer, composeTo, openDraft } from "./letters";
import { drafts, reveal, showing, spotOf } from "./mail";
import { engine } from "./native";
import { linkThis } from "./signin";
import { showMain } from "./windows";

export const linkTo = (thread: string) => `https://lihua.app/open#${thread}`;

/** Shows a conversation, or a letter that was not sent, for whoever comes from outside Lihua. */
export function turnTo(id: string) {
  showMain();
  const draft = drafts().find((one) => one.id === id);
  if (draft) return openDraft(draft);
  try {
    reveal(id);
  } catch {
    complain(t("link.gone"));
  }
}

/** The same, and begins an answer to it. */
export function replyTo(id: string) {
  turnTo(id);
  if (showing(id).length) answer(spotOf(id), false);
}

/** Shows what a link leads to, or the letter it asks for, and does nothing else. */
export const followLinks = () =>
  UrlScheme.on("open", ({ url }) => {
    showMain();
    const { protocol, host, pathname, search } = new URL(url);
    if (protocol === "mailto:") return composeTo(url);
    if (host === "link") return linkThis(decodeURIComponent(search.slice(1)));
    // Somebody has signed in at Microsoft on a phone, which has ended the app meanwhile. Nobody waits for them here.
    if (host === "approved") return;
    // Assistants see an id with how many letters there are, as in `thr_x.4`.
    const [id] = host.split(".");
    if (!id) return;
    // A button of a notification on an Android phone leads there.
    if (pathname === "/reply") return replyTo(id);
    turnTo(id);
  });

/** Whether links to mail addresses, on web pages and in other apps, lead here. The system keeps this. */
export const mailApp = signal(false);
export const readMailApp = async () => mailApp.set(await engine.isMailApp());
export const becomeMailApp = () => trying(() => engine.becomeMailApp().then(readMailApp));
