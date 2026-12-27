// The keys of the main window. What has one with ⌘ has it from the menu bar; here are those that go without, which rest
// while the user types, and the few that never rest.
import { keymap } from "nsh";
import { t } from "nsh/i18n";
import { toast } from "../ui/Toast";
import { askLater, asking } from "./later";
import { answer, close, compose, foldUp, forward, onDesk, respond, throwLit, writing } from "./letters";
import * as mail from "./mail";
import { askFolder } from "./menus";
import { putBack, taken } from "./pictures";
import { letterKeys, setLetterKeys } from "./prefs";
import { shortcuts, type Shortcut } from "./shortcuts";
import { signingIn } from "./signin";
import { paletteOpen } from "./windows";

/** What a letter on the keyboard does by itself, for whoever switched that on. */
const alone: Partial<Record<Shortcut, () => unknown>> = {
  done: () => mail.inHand().every(mail.filed) || mail.finish(),
  later: () => mail.inHand().every(mail.filed) || askLater(),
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
  activity: () => mail.agents().length && mail.go("activity"),
  search: () => mail.search(""),
  inbox: () => mail.go("inbox"),
  laterPage: () => mail.go("later"),
  donePage: () => mail.go("done"),
  pinsPage: () => mail.go("pinned"),
  sentPage: () => mail.go("sent"),
  draftsPage: () => mail.go("drafts"),
};

/** Leaves the innermost thing that is open. */
function back() {
  if (paletteOpen()) paletteOpen.set(false);
  else if (taken()) putBack();
  else if (asking()) asking.set(null);
  else if (signingIn()) signingIn()!.back();
  else if (onDesk()) close(onDesk()!);
  else if (writing() || mail.pulled()) foldUp();
  else if (mail.picks().length) mail.letGo();
  else if (mail.query() !== null) mail.search(null);
}

/** Whether somebody who pressed such a letter was told already that they can be switched on. */
let told = false;

export function bindKeys() {
  // The list's keys rest while something is open over it, or something is being
  // written: letters are for that then, wherever the focus is.
  const free = (run: () => unknown) => () => {
    if (!paletteOpen() && !taken() && !asking() && !signingIn() && !writing()) run();
  };
  const walk = { j: 1, down: 1, k: -1, up: -1 };
  for (const [key, by] of Object.entries(walk)) {
    const on = () => key.length > 1 || letterKeys();
    keymap.bind(
      key,
      free(() => on() && mail.move(by)),
      { repeat: true },
    );
    keymap.bind(
      `shift+${key}`,
      free(() => on() && mail.stretch(by)),
      { repeat: true },
    );
  }
  for (const [what, run] of Object.entries(alone)) {
    const key: string | undefined = shortcuts[what as Shortcut][1];
    const tell = () => {
      if (!mail.mailbox() || told) return;
      told = true;
      toast(t("keys.off"), { label: t("keys.on"), run: () => setLetterKeys(true) });
    };
    if (key)
      keymap.bind(
        key,
        free(() => (letterKeys() ? run() : tell())),
      );
  }
  keymap.bind({
    "mod+a": free(mail.pickAll),
    "mod+z": free(() => mail.undo()),
    // The menu for it has others in it, so it cannot have a key.
    [shortcuts.folder[0]]: free(askFolder),
    backspace: free(() => throwLit() || mail.trash()),
    // Writes back to the letter that is open.
    enter: free(() => answer(false)),
  });
  // These work while writing too, before the editor's own.
  const always = { when: "always", overFocused: true } as const;
  keymap.bind(shortcuts.palette[0], () => mail.mailbox() && paletteOpen.update((open) => !open), always);
  keymap.bind("escape", back, always);
}
