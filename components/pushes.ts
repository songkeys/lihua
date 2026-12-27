// What a push does to a letter in the list. The user chooses that; what is done more often takes the shorter way.
import { t } from "nsh/i18n";
import { askLater, placeAt } from "../src/later";
import { sending, throwOut } from "../src/letters";
import {
  block,
  filed,
  finish,
  foldersFor,
  home,
  keeps,
  outgoing,
  page,
  picks,
  spam,
  strange,
  togglePin,
  toggleRead,
  toInbox,
  trash,
  welcome,
} from "../src/mail";
import { askFolder } from "../src/menus";
import type { Draft, Thread } from "../src/native";
import { type Push, swipes } from "../src/prefs";
import type { IconName } from "../ui/icons";
import type { Act, Sides } from "../ui/Swipe";

/** How each shows, in the list and in the settings. */
export const looks: Record<Exclude<Push, "none">, readonly [IconName, Act["tone"]]> = {
  done: ["check", "done"],
  later: ["alarm-clock", "primary"],
  read: ["mail-open", "primary"],
  pin: ["pin", "pin"],
  folder: ["folder", "primary"],
  trash: ["trash-2", "destructive"],
  spam: ["octagon-alert", "destructive"],
};

/** What a menu over a row is about: all that were picked, if it is one of them. */
export const among = (thread: Thread) => (picks().some((one) => one.id === thread.id) ? picks() : [thread]);

/** What the user chose, where it makes sense for a letter. */
function chosen(push: Push, thread: Thread): Act | undefined {
  if (push === "none") return;
  const them = among(thread);
  const [icon, tone] = looks[push];
  const act = (name: string, run: () => void, more?: Partial<Act>): Act => ({ icon, tone, name, run, ...more });
  switch (push) {
    case "done":
      return filed(thread)
        ? act(t("page.inbox"), () => toInbox(them), { icon: "inbox", tone: "primary", leaves: true })
        : act(t("act.done"), () => finish(them), { leaves: true });
    case "later":
      return filed(thread) ? undefined : act(t("act.later"), () => askLater(them, thread.id), { asks: true });
    case "read": {
      // What the user sent themselves is not to be read.
      if (outgoing()) return;
      const unread = them.some((one) => one.unread);
      return act(t(unread ? "read" : "unread"), () => toggleRead(them), { icon: unread ? "mail-open" : "mail" });
    }
    case "pin": {
      if (!keeps(thread)) return;
      const pinned = them.every((one) => one.pinned);
      const leaves = home() || (page() === "pinned" && pinned);
      return act(t(pinned ? "act.unpin" : "act.pin"), () => togglePin(them), {
        icon: pinned ? "pin-off" : "pin",
        leaves,
      });
    }
    case "folder":
      if (!foldersFor(them).length) return;
      return act(t("swipes.folder"), () => askFolder(them, placeAt(thread.id)), { asks: true });
    case "trash":
      return thread.place === "trash" ? undefined : act(t("act.trash"), () => trash(them), { leaves: true });
    case "spam":
      return thread.place === "spam" ? undefined : act(t("page.spam"), () => spam(them), { leaves: true });
  }
}

/** What two fingers do to a row. */
export function sides(thread: Thread): Sides {
  if (!strange(thread)) {
    const by = (name: keyof typeof swipes) => chosen(swipes[name][0](), thread);
    return { right: { near: by("right"), far: by("right.far") }, left: { near: by("left"), far: by("left.far") } };
  }
  // Whoever was let in long ago stays that, if they were picked along.
  const waiting = among(thread).filter(strange);
  return {
    right: {
      near: {
        icon: "user-round-check",
        name: t("screener.welcome"),
        tone: "primary",
        leaves: true,
        run: () => welcome(waiting),
      },
    },
    left: {
      far: { icon: "ban", name: t("screener.block"), tone: "destructive", leaves: true, run: () => block(waiting) },
    },
  };
}

/** The same for a letter that did not leave yet. By the time it is thrown out its row may be used for another. */
export function draftSides(draft: Draft): Sides {
  const [icon, tone] = looks.trash;
  const out: Act = { icon, tone, name: t("act.trash"), leaves: true, run: () => throwOut(draft) };
  return { right: {}, left: sending(draft) ? {} : { far: out } };
}
