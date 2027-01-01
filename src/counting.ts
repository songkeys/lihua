// What assistants send. Each letter of theirs counts down for a minute before it leaves, and is shown meanwhile for the
// user to read it, to stop it or to have it leave at once.
import { computed, effect, signal, untracked } from "nsh";
import { attempt, drafts, glide, onHappened } from "./mail";
import { type Draft, engine } from "./native";
import { two } from "./text";

/** How long the engine gives the user for that. */
const MINUTE = 60_000;

/** The time, as long as one of them counts down. */
const now = signal(Date.now());

/** Whether an assistant sends it, and nothing but the time keeps it here. */
const theirs = ({ state, agent, error }: Draft) => state === "queued" && agent !== null && error === null;

/** How long it is here yet, as a clock has it, or `null` if it is none of those. */
export function left(draft: Draft) {
  const ms = theirs(draft) ? draft.sendAt! - now() : 0;
  const seconds = Math.ceil(ms / 1000);
  return ms > 0 && ms <= MINUTE ? `${Math.floor(seconds / 60)}:${two(seconds % 60)}` : null;
}

/** One that is shown, and what became of it: it was stopped, or it left, maybe just before it was to be stopped. */
export type Card = {
  draft: Draft;
  end?: "stopped" | "sent" | "late";
  /** Until when it is shown, and whether that is over and it fades. */
  until: number;
  fades?: boolean;
};

/** The newest first. */
export const cards = signal<Card[]>([]);
/** Whether the pointer is on them. Nothing goes meanwhile. */
export const held = signal(false);

const fading = (card: Card): Card => ({ ...card, fades: true, until: Date.now() + 200 });

/** Whether it is on its way. What the user sends in Lihua itself is told of there, with a way back. */
const leaves = (draft: Draft) =>
  draft.state === "sending" || theirs(draft) || (draft.state === "queued" && draft.sendAt! <= Date.now());

/** One of them as it stands now, or nothing if it is gone. */
function goOn(card: Card): Card[] {
  const time = Date.now();
  const draft = drafts().find(({ id }) => id === card.draft.id);
  const isOut = card.end === "sent" || card.end === "late";
  if (draft && !isOut && leaves(draft)) return [{ draft, until: Infinity }];
  if (card.fades) return card.until > time ? [card] : [];
  let next = card;
  if (!isOut) {
    // It was thrown away, or it left, which is heard in a moment.
    if (!draft) next = { ...card, until: Math.min(card.until, time + 1000) };
    else if (draft.state !== "waiting") return [fading(card)];
    else next = card.end ? { ...card, draft } : { draft, end: "stopped", until: time + 8000 };
  }
  return [next.until > time || held() ? next : fading(next)];
}

/** Takes in how they stand now. */
function look() {
  const before = cards();
  now.set(Date.now());
  const fresh = drafts().filter((draft) => left(draft) && !before.some((card) => card.draft.id === draft.id));
  const after = [
    ...fresh.sort((a, b) => b.sendAt! - a.sendAt!).map((draft) => ({ draft, until: Infinity })),
    ...before.flatMap(goOn),
  ];
  if (after.length !== before.length) glide(0);
  cards.set(after);
}

/** Takes one of them away. */
export function away(draft: Draft) {
  held.set(false);
  cards.set(cards().map((card) => (card.draft.id === draft.id ? fading(card) : card)));
}

/** Keeps it here, for the user to do with it what they want. */
export const stop = (draft: Draft) => attempt(() => engine.unsend(draft));
/** Has it leave without the rest of its minute. */
export const letGo = (draft: Draft) => attempt(() => engine.send(draft, null));

export function followCounting() {
  const some = computed(() => cards().length > 0);
  effect(() => {
    drafts();
    untracked(look);
  });
  effect(() => {
    if (!some()) return;
    const timer = setInterval(look, 250);
    return () => clearInterval(timer);
  });
  effect(() => {
    // One that is to leave at some later time is shown a minute before that.
    const shown = drafts().flatMap((draft) => (theirs(draft) ? [draft.sendAt! - MINUTE - now()] : []));
    const next = Math.min(...shown.filter((ms) => ms > 0));
    if (next === Infinity) return;
    const timer = setTimeout(look, Math.min(next, 2 ** 31 - 1));
    return () => clearTimeout(timer);
  });
  onHappened((event) => {
    if (event.type !== "sent") return;
    const until = Date.now() + 4000;
    const out = ({ draft, end }: Card): Card => ({ draft, end: end ? "late" : "sent", until });
    cards.set(cards().map((card) => (card.draft.id === event.draftId ? out(card) : card)));
  });
}
