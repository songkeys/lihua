// The keys of the windows with letters in them. Most of those with ⌘ work from the menu bar; here are the others, which
// rest while the user types, and the few that never rest.
import { cleanup, effect, keymap } from "nsh";
import { t } from "nsh/i18n";
import { BackHandler } from "nsh/mobile";
import { covered } from "../phone/nav";
import { closeMenu, menuOpen } from "../ui/Menu";
import { toast } from "../ui/Toast";
import { backspace } from "../ui/backspace";
import { touch } from "../ui/touch";
import { small } from "./desk";
import { askFolder, question } from "./folders";
import { askLater, asking } from "./later";
import {
  answer,
  close,
  closeApart,
  compose,
  foldUp,
  forward,
  intoWindow,
  onDesk,
  respond,
  throwLit,
  writing,
} from "./letters";
import * as mail from "./mail";
import { MAIN, type Spot } from "./mail";
import { putBack, taken } from "./pictures";
import { letterKeys, setLetterKeys } from "./prefs";
import { askPrint } from "./print";
import { keysOf, type Shortcut } from "./shortcuts";
import { signingIn } from "./signin";
import { closeSettings, inSettings, openSettings, paletteOpen, showMain } from "./windows";

/** What the keys do that the user can change: these with the letter that is open there. */
const deeds = (at: Spot) => {
  const them = () => mail.inHand(at);
  return {
    done: () => them().every(mail.filed) || mail.finish(them()),
    later: () => mail.defers(them()) && askLater(them(), undefined, at.window),
    trash: () => (at === MAIN && throwLit()) || mail.trash(them()),
    undo: () => mail.undo(),
    pin: () => mail.togglePin(them()),
    folder: () => askFolder(them(), undefined, at.window),
    read: () => mail.toggleRead(them()),
    reply: () => answer(at, false),
    replyAll: () => answer(at, true),
    forward: () => forward(at),
    compose: () => compose(),
    window: () => intoWindow(at)?.(),
    print: () => askPrint(at),
    // Yes and no, to whatever is asked under the letter.
    welcome: () => (them().every(mail.strange) ? mail.welcome(them()) : respond(at, "accepted")),
    block: () => (them().every(mail.strange) ? mail.block(them()) : respond(at, "declined")),
  } satisfies Partial<Record<Shortcut, () => unknown>>;
};
/** And these in the main window alone. */
const turns = {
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
} satisfies Partial<Record<Shortcut, () => unknown>>;
/** Those that the menu bar has no key for: the system does what it says, or it is not always there. */
const unlisted: Shortcut[] = ["undo", "trash", "welcome", "block", "activity"];

/** The way out of the innermost thing that is open there. In the end the window of a letter is closed. */
function wayOut(at: Spot): (() => unknown) | null {
  const main = at === MAIN;
  if (mail.closing()) return null;
  if (menuOpen()) return closeMenu;
  if (main && paletteOpen()) return () => paletteOpen.set(false);
  if (taken(at.window)) return putBack;
  if (asking()?.window === at.window) return () => asking.set(null);
  if (question()?.window === at.window) return () => question.set(null);
  if (main && signingIn()) return signingIn()!.back;
  if (touch && !small() && inSettings()) return closeSettings;
  if (main && onDesk()) return () => close(onDesk()!);
  if (writing(at) || at.pulled()) return () => foldUp(at);
  if (!main) return () => closeApart(at);
  if (mail.picks().length || mail.choosing()) return mail.letGo;
  if (mail.query() !== null) return mail.endSearch;
  return null;
}

/**
 * Android's button for going back: out of what is open, from any other page to the inbox, and from there out of the app,
 * which the system does by itself. From a letter that covers the list its page goes back.
 */
export function bindBack() {
  effect(() => {
    const letter = small() && covered() && !mail.inside();
    const out = letter ? null : (wayOut(MAIN) ?? (mail.page() === "inbox" ? null : () => mail.go("inbox")));
    return out ? BackHandler.on("press", () => (out(), true)) : undefined;
  });
}

/**
 * While the user types what they look for, the arrows go through what there is, and with nothing typed Backspace takes
 * back a filter. What this returns is the field's `onKeyPress`.
 */
export function bindSearch() {
  effect(() => {
    // On a phone the first letter that they came to would lie over it all.
    if (mail.typing() && !small())
      cleanup(keymap.bind({ down: () => mail.step(1), up: () => mail.step(-1) }, { when: "always", repeat: true }));
  });
  return backspace(mail.typing, mail.query, () => {
    // Whoever looks through the open letter on a phone sees no filter there.
    if (small() && mail.inside()) return;
    if (mail.filters().length) mail.narrow(mail.filters().slice(0, -1));
  });
}

/** Whether somebody who pressed such a letter was told already that they can be switched on. */
let told = false;

export function bindKeys(at = MAIN) {
  const main = at === MAIN;
  const does = deeds(at);
  // These work while writing too, before the editor's own.
  const always = { when: "always", overFocused: true } as const;
  keymap.bind("escape", () => wayOut(at)?.(), always);
  // All others rest while something is open over the letters, or something is being
  // written: letters are for that then, wherever the focus is.
  const free = (run: () => unknown) => () => {
    const asks = [asking(), question()].some((one) => one?.window === at.window) || (main && signingIn());
    if (mail.closing() || taken(at.window) || asks || writing(at) || (main && (paletteOpen() || inSettings()))) return;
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
    for (const [key, by] of Object.entries(main ? { j: 1, down: 1, k: -1, up: -1 } : {})) {
      const walk = (run: (by: number) => void) => free(() => (key.length > 1 || letterKeys()) && run(by));
      bound.push(keymap.bind({ [key]: walk(mail.move), [`shift+${key}`]: walk(mail.stretch) }, { repeat: true }));
    }
    if (main) bound.push(keymap.bind("mod+a", free(mail.pickAll)));
    bound.push(
      keymap.bind({
        "mod+z": free(does.undo),
        backspace: free(does.trash),
        // Writes back to the letter that is open.
        enter: free(does.reply),
      }),
    );
    for (const [what, run] of Object.entries(main ? { ...does, ...turns } : does)) {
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
    if (held && main) bound.push(keymap.bind(held, find, always));
    return () => bound.forEach((remove) => remove());
  });
}
