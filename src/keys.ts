// The keys. Plain letters rest while the user types.
import { keymap } from "nsh";
import { askLater, asking } from "./later";
import { answer, close, forward, openDraft, post, reply, send } from "./letters";
import * as mail from "./mail";
import { original } from "./reader";
import { paletteOpen } from "./windows";

/** Sends what is being written, or gives the word an agent waits for. */
function approve(done: boolean) {
  const letter = reply();
  if (letter) return send(letter, { done });
  const shown = mail.conversation()?.drafts ?? mail.drafts().filter((d) => d.id === mail.selected());
  const draft = shown.find((d) => d.state === "waiting");
  if (draft) post(draft, { done });
}

/** Opens what the keys stopped at, where that takes more than stopping. */
function open() {
  if (mail.selected() === mail.FOLD) return mail.toggleMachines();
  const draft = mail.drafts().find((d) => d.id === mail.selected());
  if (draft) openDraft(draft);
}

/** Leaves the innermost thing that is open. */
function back() {
  const letter = reply();
  if (paletteOpen()) paletteOpen.set(false);
  else if (asking()) asking.set(null);
  else if (letter) close(letter);
  else if (original()) original.set(null);
  else if (mail.picks().length) mail.select(null);
  else if (mail.query() !== null) mail.search(null);
  else mail.select(null);
}

export function bindKeys() {
  const covered = () => paletteOpen() || asking() !== null;
  // The list's keys rest while something is open over it, or a reply is being
  // written: letters are for the reply then, wherever the focus is.
  const free = (run: () => void) => () => {
    if (!covered() && !reply()) run();
  };
  const walk = { j: 1, down: 1, k: -1, up: -1 };
  for (const [key, by] of Object.entries(walk))
    keymap.bind(
      key,
      free(() => mail.move(by)),
      { repeat: true },
    );
  for (const [key, by] of Object.entries(walk))
    keymap.bind(
      `shift+${key}`,
      free(() => mail.stretch(by)),
      { repeat: true },
    );
  keymap.bind({
    "mod+a": free(mail.pickAll),
    e: free(() => (mail.selected() === mail.FOLD ? mail.sweep("machines") : mail.finish())),
    h: free(() => askLater()),
    l: free(() => askLater()),
    z: free(() => mail.undo()),
    "mod+z": free(() => mail.undo()),
    p: free(() => mail.togglePin()),
    u: free(() => mail.toggleRead()),
    r: free(() => answer(false)),
    "shift+r": free(() => answer(true)),
    f: free(() => forward()),
    y: free(() => mail.inHand().every(mail.strange) && mail.welcome()),
    n: free(() => mail.inHand().every(mail.strange) && mail.block()),
    m: free(() => mail.toggleMachines()),
    a: free(() => mail.go("activity")),
    backspace: free(() => mail.trash()),
    enter: free(open),
    "1": free(() => mail.go("inbox")),
    "2": free(() => mail.go("later")),
    "3": free(() => mail.go("done")),
    "4": free(() => mail.go("screener")),
    "/": free(() => mail.search("")),
  });
  // These work while writing too, before the editor's own.
  const always = { when: "always", overFocused: true } as const;
  keymap.bind("mod+k", () => mail.mailbox() && paletteOpen.update((open) => !open), always);
  keymap.bind("mod+enter", () => !covered() && approve(false), always);
  keymap.bind("mod+shift+enter", () => !covered() && approve(true), always);
  keymap.bind("escape", back, always);
}
