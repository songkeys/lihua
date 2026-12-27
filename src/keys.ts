// The keys of the main window. Most of those with ⌘ work from the menu bar; here are the others, which rest while the user
// types, and the few that never rest.
import { effect, keymap, lifecycle } from "nsh";
import { t } from "nsh/i18n";
import { closeMenu, menuOpen } from "../ui/Menu";
import { toast } from "../ui/Toast";
import { askFolder, question } from "./folders";
import { askLater, asking } from "./later";
import { answer, close, compose, foldUp, forward, onDesk, respond, throwLit, writing } from "./letters";
import * as mail from "./mail";
import { putBack, taken } from "./pictures";
import { letterKeys, setLetterKeys } from "./prefs";
import { keysOf, type Shortcut } from "./shortcuts";
import { signingIn } from "./signin";
import { openSettings, paletteOpen } from "./windows";

/** What the keys do that the user can change. */
const runs: Record<Shortcut, () => unknown> = {
  done: () => mail.inHand().every(mail.filed) || mail.finish(),
  later: () => mail.inHand().every(mail.filed) || askLater(),
  trash: () => throwLit() || mail.trash(),
  undo: () => mail.undo(),
  pin: () => mail.togglePin(),
  folder: () => askFolder(),
  read: () => mail.toggleRead(),
  reply: () => answer(false),
  replyAll: () => answer(true),
  forward: () => forward(),
  compose: () => compose(),
  // Yes and no, to whatever is asked under the letter.
  welcome: () => (mail.inHand().every(mail.strange) ? mail.welcome() : respond("accepted")),
  block: () => (mail.inHand().every(mail.strange) ? mail.block() : respond("declined")),
  fetch: () => mail.mailbox() === "own" && mail.fetchMail(),
  search: () => mail.search(""),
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

/** Leaves the innermost thing that is open. */
function back() {
  if (mail.closing()) return;
  if (menuOpen()) closeMenu();
  else if (paletteOpen()) paletteOpen.set(false);
  else if (taken()) putBack();
  else if (asking()) asking.set(null);
  else if (question()) question.set(null);
  else if (signingIn()) signingIn()!.back();
  else if (onDesk()) close(onDesk()!);
  else if (writing() || mail.pulled()) foldUp();
  else if (mail.picks().length) mail.letGo();
  else if (mail.query() !== null) mail.search(null);
}

/** Whether somebody who pressed such a letter was told already that they can be switched on. */
let told = false;

export function bindKeys() {
  // These work while writing too, before the editor's own.
  const always = { when: "always", overFocused: true } as const;
  keymap.bind("escape", back, always);
  // As with those of the system, no menu stays open once another app is in front.
  effect(() => void (lifecycle() !== "active" && queueMicrotask(closeMenu)));
  // The list's keys rest while something is open over it, or something is being
  // written: letters are for that then, wherever the focus is.
  const free = (run: () => unknown) => () => {
    if (mail.closing() || paletteOpen() || taken() || asking() || question() || signingIn() || writing()) return;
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
    const find = () => mail.mailbox() && !mail.closing() && paletteOpen.update((open) => !open);
    if (held) bound.push(keymap.bind(held, find, always));
    return () => bound.forEach((remove) => remove());
  });
}
