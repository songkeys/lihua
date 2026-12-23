// Letters being written: the reply under a conversation and the ones in their
// own windows. A letter is saved as a draft while it is written.
import { batch, type Signal, signal } from "nsh";
import { t } from "nsh/i18n";
import { complain } from "../ui/Toast";
import { type Draft, type DraftFile, engine, type Message, type Person, type Write } from "./native";
import { account, accounts, conversation, load, offer, onHappened, select, settings } from "./mail";
import { moment } from "./text";

export type Letter = {
  kind: Write["kind"];
  messageId: string | null;
  /** The stored draft, once there is one. */
  id: Signal<string | null>;
  /** The agent that wrote it first. */
  agent: string | null;
  accountId: Signal<string>;
  to: Signal<Person[]>;
  cc: Signal<Person[]>;
  bcc: Signal<Person[]>;
  subject: Signal<string>;
  body: Signal<string>;
  files: Signal<DraftFile[]>;
  /** What the store has, to tell whether there is anything to save. */
  saved: string;
};

/** The reply under the open conversation. */
export const reply = signal<Letter | null>(null);
/** The letters in windows of their own. */
export const letters = signal<Letter[]>([]);

function letter(from: Write | Draft): Letter {
  const made: Letter = {
    kind: from.kind,
    messageId: from.messageId,
    id: signal("id" in from ? from.id : null),
    agent: "agent" in from ? from.agent : null,
    accountId: signal(from.accountId),
    to: signal(from.to),
    cc: signal(from.cc),
    bcc: signal(from.bcc),
    subject: signal(from.subject),
    body: signal(from.body),
    files: signal(from.files),
    saved: "",
  };
  made.saved = JSON.stringify(written(made));
  return made;
}

const written = (letter: Letter): Write => ({
  accountId: letter.accountId(),
  kind: letter.kind,
  messageId: letter.messageId,
  to: letter.to(),
  cc: letter.cc(),
  bcc: letter.bcc(),
  subject: letter.subject(),
  body: letter.body(),
  files: letter.files(),
});

/** Keeps what changed. */
export function save(letter: Letter) {
  const write = written(letter);
  const now = JSON.stringify(write);
  if (now === letter.saved) return;
  try {
    letter.id.set(engine.write(letter.id(), write).id);
    letter.saved = now;
  } catch (error) {
    complain((error as Error).message);
  }
}

/** Reads all of a letter, so an effect that calls it runs again at every change. */
save.watch = (letter: Letter) => void written(letter);

const drop = (gone: Letter) =>
  batch(() => {
    if (reply() === gone) reply.set(null);
    letters.set(letters().filter((letter) => letter !== gone));
  });

/** Puts it away; what was written stays in Drafts. */
export function close(letter: Letter) {
  save(letter);
  drop(letter);
  load();
}

export function discard(letter: Letter) {
  const id = letter.id();
  if (id) engine.discard(id);
  drop(letter);
  load();
}

/** Whether it says something to someone. */
export const ready = (letter: Letter) =>
  letter.to().length + letter.cc().length + letter.bcc().length > 0 &&
  (letter.kind === "forward" || letter.files().length > 0 || letter.body().trim() !== "");

export function send(letter: Letter, at: number | null = null) {
  if (!ready(letter)) return;
  try {
    const { id } = engine.write(letter.id(), written(letter));
    letter.id.set(id);
    post(id, at, letter);
    drop(letter);
  } catch (error) {
    complain((error as Error).message);
  }
}

/** Sends a stored draft, with a moment to take it back. */
export function post(id: string, at: number | null = null, from?: Letter) {
  engine.send(id, at);
  load();
  const back = () => {
    const draft = engine.unsend(id);
    load();
    if (from && letters().length === 0 && from.kind === "reply") reply.set(letter(draft));
    else openDraft(draft);
  };
  if (at) offer(t("said.scheduled", { time: moment(at) }), back);
  else if (settings().undoSendSeconds) offer(t("said.sending"), back, settings().undoSendSeconds * 1000 - 300);
}

/** Moves the reply out of the conversation into a window. */
export function popOut(letter: Letter) {
  batch(() => {
    if (reply() === letter) reply.set(null);
    letters.set([...letters(), letter]);
  });
}

/** Opens a draft where it belongs: under its conversation, or in a window. */
export function openDraft(draft: Draft) {
  if (letters().some((open) => open.id() === draft.id)) return;
  if (draft.kind === "reply" && draft.threadId) {
    select(draft.threadId);
    reply.set(letter(draft));
  } else letters.set([...letters(), letter(draft)]);
}

const last = () => conversation()?.messages.findLast((message) => !message.outgoing) ?? conversation()?.messages.at(-1);

export function answer(all: boolean, to: Message | undefined = last()) {
  if (!to) return;
  const kept = conversation()?.drafts.find((draft) => draft.kind === "reply" && draft.state === "editing");
  reply.set(letter(kept ?? engine.reply(to.id, all)));
}

export function forward(message: Message | undefined = conversation()?.messages.at(-1)) {
  if (message) letters.set([...letters(), letter(engine.forward(message.id))]);
}

export function compose(to: Person[] = []) {
  const accountId = account() ?? accounts()[0]?.id;
  if (!accountId) return;
  const blank = { cc: [], bcc: [], subject: "", body: "", files: [] };
  letters.set([...letters(), letter({ accountId, kind: "new", messageId: null, to, ...blank })]);
}

onHappened((event) => {
  if (event.type === "notSent") {
    load();
    complain(event.error);
  }
});
