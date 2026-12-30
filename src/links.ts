// Every conversation has a link, which the user can keep with their notes, and which assistants give along with what
// they say. Many of those only open pages, so it is one: that of the server, which hands it on to the app and hears
// nothing of what is behind the #.
import { UrlScheme } from "nsh";
import { t } from "nsh/i18n";
import { complain } from "../ui/Toast";
import { openDraft } from "./letters";
import { drafts, reveal } from "./mail";
import { linkThis } from "./signin";
import { showMain } from "./windows";

export const linkTo = (thread: string) => `https://lihua.app/open#${thread}`;

/** Shows what a link leads to, and does nothing else. */
export const followLinks = () =>
  UrlScheme.on("open", ({ url }) => {
    showMain();
    const { host, search } = new URL(url);
    if (host === "link") return linkThis(decodeURIComponent(search.slice(1)));
    // Assistants see an id with how many letters there are, as in `thr_x.4`.
    const [id] = host.split(".");
    if (!id) return;
    const draft = drafts().find((one) => one.id === id);
    if (draft) return openDraft(draft);
    try {
      reveal(id);
    } catch {
      complain(t("link.gone"));
    }
  });
