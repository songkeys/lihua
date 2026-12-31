// The keys of the main window. Most of those with ⌘ work from the menu bar; here are the others, which rest while the user
// types, and the few that never rest.
import { cleanup, effect, keymap } from "nsh";
import { t } from "nsh/i18n";
import { BackHandler } from "nsh/mobile";
import { covered } from "../phone/nav";
import { closeMenu, menuOpen } from "../ui/Menu";
import { toast } from "../ui/Toast";
import { touch } from "../ui/touch";
import { small } from "./desk";
import { askFolder, question } from "./folders";
import { askLater, asking } from "./later";
import { answer, close, compose, foldUp, forward, onDesk, popOut, respond, throwLit, writing } from "./letters";
import * as mail from "./mail";
import { MAIN } from "./mail";
import { putBack, taken } from "./pictures";
import { letterKeys, setLetterKeys } from "./prefs";
import { keysOf, type Shortcut } from "./shortcuts";
import { signingIn } from "./signin";
import { closeSettings, inSettings, openSettings, paletteOpen, showMain } from "./windows";

/** What the keys do that the user can change. */
const runs: Record<Shortcut, () => unknown> = {
  done: () => mail.inHand().every(mail.filed) || mail.finish(),
  later: () => mail.defers(mail.inHand()) && askLater(),
  trash: () => throwLit() || mail.trash(),
  undo: () => mail.undo(),
  pin: () => mail.togglePin(),
  folder: () => askFolder(),
  read: () => mail.toggleRead(),
  reply: () => answer(MAIN, false),
  replyAll: () => answer(MAIN, true),
  forward: () => forward(MAIN),
  compose: () => compose(),
  window: () => writing(MAIN) && popOut(writing(MAIN)!),
  // Yes and no, to whatever is asked under the letter.
  welcome: () => (mail.inHand().every(mail.strange) ? mail.welcome() : respond(MAIN, "accepted")),
  block: () => (mail.inHand().every(mail.strange) ? mail.block() : respond(MAIN, "declined")),
  fetch: () => mail.mailbox() === "own" && mail.fetchMail(),
  search: () => mail.find(),
  palette: () => mail.mailbox() && paletteOpen.set(true),
  inbox: () => mail.go("inbox"),
  laterPage: () => mail.go("later"),
  donePage: () => mail.go("done"),
  pinsPage: () => mail.go("pinned"),
  sentPage: () => mail.go("sent"),
  draftsPage: () => mail.go("drafts"),
  trashPage: () => mail.go("trash"),
  spamPage: () => mail.go("spam"),
  activity: () => mail.agents().length && mail.go("activity"),
  settings: () => openSettings(),
};
/** Those that the menu bar has no key for: the system does what it says, or it is not always there. */
const unlisted: Shortcut[] = ["undo", "trash", "welcome", "block", "activity"];

/** The way out of the innermost thing that is open. */
function wayOut(): (() => unknown) | null {
  if (mail.closing()) return null;
  if (menuOpen()) return closeMenu;
  if (paletteOpen()) return () => paletteOpen.set(false);
  if (taken()) return putBack;
  if (asking()?.window === "main") return () => asking.set(null);
  if (question()) return () => question.set(null);
  if (signingIn()) return signingIn()!.back;
  if (touch && !small() && inSettings()) return closeSettings;
  if (onDesk()) return () => close(onDesk()!);
  if (writing(MAIN) || mail.pulled()) return () => foldUp(MAIN);
  if (mail.picks().length || mail.choosing()) return mail.letGo;
  if (mail.query() !== null) return () => mail.search(null);
  return null;
}

/**
 * Android's button for going back: out of what is open, from any other page to the inbox, and from there out of the app,
 * which the system does by itself. From a letter that covers the list its page goes back.
 */
export function bindBack() {
  effect(() => {
    const letter = small() && covered() && !mail.inside();
    const out = letter ? null : (wayOut() ?? (mail.page() === "inbox" ? null : () => mail.go("inbox")));
    return out ? BackHandler.on("press", () => (out(), true)) : undefined;
  });
}

/**
 * While the user types what they look for, the arrows go through what there is, and with nothing typed Backspace takes
 * back a filter.
 */
export const bindSearch = () =>
  effect(() => {
    // On a phone the first letter that they came to would lie over it all.
    if (!mail.typing() || small()) return;
    cleanup(keymap.bind({ down: () => mail.step(1), up: () => mail.step(-1) }, { when: "always", repeat: true }));
    const filters = mail.filters();
    if (!mail.query() && filters.length)
      cleanup(keymap.bind("backspace", () => mail.narrow(filters.slice(0, -1)), { when: "always", forFocus: true }));
  });

/** Whether somebody who pressed such a letter was told already that they can be switched on. */
let told = false;

export function bindKeys() {
  // These work while writing too, before the editor's own.
  const always = { when: "always", overFocused: true } as const;
  keymap.bind("escape", () => wayOut()?.(), always);
  // The list's keys rest while something is open over it, or something is being
  // written: letters are for that then, wherever the focus is.
  const free = (run: () => unknown) => () => {
    const asks = asking()?.window === "main" || question() || signingIn();
    if (mail.closing() || paletteOpen() || taken() || asks || writing(MAIN) || inSettings()) return;
    run();
  };
  const tell = () => {
    if (!mail.mailbox() || told) return;
    told = true;
    toast(t("keys.off"), { label: t("keys.on"), run: () => setLetterKeys(true) });
  };
  effect(() => {
    // A menu has them all to itself, and finds what is in it by its letters.
    if (menuOpen()) return;
    const bound: (() => void)[] = [];
    for (const [key, by] of Object.entries({ j: 1, down: 1, k: -1, up: -1 })) {
      const walk = (run: (by: number) => void) => free(() => (key.length > 1 || letterKeys()) && run(by));
      bound.push(keymap.bind({ [key]: walk(mail.move), [`shift+${key}`]: walk(mail.stretch) }, { repeat: true }));
    }
    bound.push(
      keymap.bind({
        "mod+a": free(mail.pickAll),
        "mod+z": free(runs.undo),
        backspace: free(runs.trash),
        // Writes back to the letter that is open.
        enter: free(runs.reply),
      }),
    );
    for (const [what, run] of Object.entries(runs)) {
      const [held, alone] = keysOf(what as Shortcut);
      const type = free(() => (letterKeys() ? run() : tell()));
      if (alone) bound.push(keymap.bind(alone, type));
      if (held && unlisted.includes(what as Shortcut)) bound.push(keymap.bind(held, free(run)));
    }
    const [held] = keysOf("palette");
    const find = () => {
      if (!mail.mailbox() || mail.closing()) return;
      paletteOpen.update((open) => !open);
      showMain();
    };
    if (held) bound.push(keymap.bind(held, find, always));
    return () => bound.forEach((remove) => remove());
  });
}
