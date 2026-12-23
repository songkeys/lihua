// The keys. Plain letters rest while the user types.
import { keymap } from "nsh";
import { askLater, asking } from "./later";
import { answer, close, forward, post, reply, send } from "./letters";
import * as mail from "./mail";
import { original } from "./reader";
import { activityOpen, paletteOpen } from "./windows";

/** Sends what is being written, or gives the word an agent waits for. */
function approve() {
  const letter = reply();
  if (letter) return send(letter);
  const draft = mail.conversation()?.drafts.find((d) => d.state === "waiting");
  if (draft) post(draft.id);
}

/** Leaves the innermost thing that is open. */
function back() {
  const letter = reply();
  if (letter) close(letter);
  else if (original()) original.set(null);
  else if (mail.query() !== null) mail.search(null);
  else if (activityOpen()) activityOpen.set(false);
  else mail.select(null);
}

export function bindKeys() {
  // The list's keys rest while something is open over it.
  const free = (run: () => void) => () => {
    if (!paletteOpen() && !asking()) run();
  };
  const walk = { j: 1, down: 1, k: -1, up: -1 };
  for (const [key, by] of Object.entries(walk)) keymap.bind(key, free(() => mail.move(by)), { repeat: true });
  keymap.bind({
    e: free(() => (mail.selected() === mail.FOLD ? mail.finishMachines() : mail.finish())),
    h: free(() => askLater()),
    l: free(() => askLater()),
    z: free(() => mail.undo()),
    p: free(() => mail.togglePin()),
    u: free(() => mail.toggleRead()),
    r: free(() => answer(false)),
    "shift+r": free(() => answer(true)),
    f: free(() => forward()),
    y: free(() => mail.page() === "screener" && mail.welcome()),
    n: free(() => mail.page() === "screener" && mail.block()),
    m: free(() => mail.toggleMachines()),
    a: free(() => activityOpen.update((open) => !open)),
    backspace: free(() => mail.trash()),
    enter: free(() => mail.selected() === mail.FOLD && mail.toggleMachines()),
    "1": free(() => mail.go("inbox")),
    "2": free(() => mail.go("later")),
    "3": free(() => mail.go("done")),
    "4": free(() => mail.go("screener")),
    "/": free(() => mail.search("")),
  });
  keymap.bind("mod+k", () => paletteOpen.update((open) => !open), { when: "always" });
  keymap.bind("mod+enter", free(approve), { when: "always" });
  keymap.bind("escape", free(back), { when: "always" });
}
