// Letters being written: the reply under a conversation and the ones in their
// own windows. A letter is saved as a draft while it is written.
import { batch, type Signal, signal } from "nsh";
import {
  command,
  createRichEditor,
  focus,
  HardBreak,
  link,
  markdown,
  type RichEditorSession,
  StarterKit,
  TableKit,
} from "nsh/base";
import { t } from "nsh/i18n";
import { complain, meanwhile } from "../ui/Toast";
import { type Draft, type DraftFile, engine, type Message, type Person, type Seen, type Write } from "./native";
import {
  account,
  accounts,
  attempt,
  conversation,
  cutOff,
  drafts,
  following,
  glide,
  load,
  offer,
  onHappened,
  put,
  select,
  selected,
  settings,
  sought,
  thrown,
} from "./mail";
import { coming, explain, moment } from "./text";

const fields = ["to", "cc", "bcc"] as const;
export type Field = (typeof fields)[number];

export type Letter = Record<Field, Signal<Person[]>> & {
  kind: Write["kind"];
  messageId: string | null;
  /** The conversation it is a reply in. */
  threadId: string | null;
  /** The draft it is kept as, once there is one. */
  kept: Signal<Seen | null>;
  /** The agent that wrote it first. */
  agent: string | null;
  accountId: Signal<string>;
  /** Which of the account's addresses it goes out from. */
  from: Signal<string>;
  /** What is typed after the people in a field and is nobody yet. */
  typed: Record<Field, Signal<string>>;
  subject: Signal<string>;
  /** Where it is written, and what it says there as Markdown. */
  editor: RichEditorSession;
  body: Signal<string>;
  files: Signal<DraftFile[]>;
  /** What the store has, to tell whether there is anything to save. */
  saved: string;
};

/** Replies being written, each under its own conversation. */
const replies = signal<Letter[]>([]);
/** The one under the open conversation. */
export const reply = () => replies().find((letter) => letter.threadId === conversation()?.thread.id) ?? null;
/** The letters in windows of their own. */
export const letters = signal<Letter[]>([]);

/** Offers what Markdown can say, since that is how drafts are kept. */
function editing(body: string) {
  const editor = createRichEditor({
    content: body,
    format: "markdown",
    extensions: [
      StarterKit.configure({
        underline: false,
        highlight: false,
        subscript: false,
        superscript: false,
        textStyle: false,
        textAlign: false,
        image: false,
        typography: false,
        trailingNode: false,
        hardBreak: false,
      }),
      TableKit,
      // Without its other key, which sends.
      HardBreak.extend({ addKeyboardShortcuts: () => ({ "Shift-Enter": command("setHardBreak") }) }),
    ],
    plugins: [link({ defaultProtocol: "https" }), markdown()],
  });
  // An unfinished letter goes on where it stopped.
  editor.run(focus("end"));
  return editor;
}

function letter(from: Write | Draft, threadId: string | null = null): Letter {
  const made: Letter = {
    kind: from.kind,
    messageId: from.messageId,
    threadId,
    kept: signal("id" in from ? from : null),
    agent: "agent" in from ? from.agent : null,
    accountId: signal(from.accountId),
    from: signal(from.from),
    to: signal(from.to),
    cc: signal(from.cc),
    bcc: signal(from.bcc),
    typed: { to: signal(""), cc: signal(""), bcc: signal("") },
    subject: signal(from.subject),
    editor: editing(from.body),
    body: signal(from.body),
    files: signal(from.files),
    saved: "",
  };
  made.saved = JSON.stringify(written(made));
  return made;
}

const ADDRESS = /^[^\s@<>,;]+@[^\s@<>,;]+\.[^\s@<>,;]+$/;

/** An address as people write them: `tom@x.com`, `Tom Whitfield <tom@x.com>`. */
export function person(text: string): Person | null {
  const [, name = "", address = text.trim()] = text.match(/^\s*"?(.*?)"?\s*<(.+)>\s*$/) ?? [];
  return ADDRESS.test(address) ? { name, address: address.toLowerCase() } : null;
}

/** Puts someone on a letter, once. */
export function enter(letter: Letter, field: Field, who: Person) {
  const people = letter[field];
  if (!people().some(({ address }) => address === who.address)) people.set([...people(), who]);
}

/** Enters the addresses that were typed and left at that. Gives what is no address. */
export function settle(letter: Letter) {
  for (const field of fields) {
    const typed = letter.typed[field];
    const who = person(typed());
    if (who) {
      enter(letter, field, who);
      typed.set("");
    } else if (typed().trim()) return typed().trim();
  }
  return null;
}

const written = (letter: Letter): Write => ({
  accountId: letter.accountId(),
  kind: letter.kind,
  messageId: letter.messageId,
  from: letter.from(),
  to: letter.to(),
  cc: letter.cc(),
  bcc: letter.bcc(),
  subject: letter.subject(),
  body: letter.body(),
  files: letter.files(),
});

/** Writes the draft. */
function store(letter: Letter) {
  const draft = engine.write(letter.kept()?.version ?? null, written(letter));
  letter.kept.set(draft);
  letter.saved = JSON.stringify(written(letter));
  return draft;
}

/** Keeps what changed. */
export function save(letter: Letter) {
  if (JSON.stringify(written(letter)) === letter.saved) return;
  try {
    store(letter);
  } catch (error) {
    complain((error as Error).message);
  }
}

/** Reads all of a letter, so an effect that calls it runs again at every change. */
save.watch = (letter: Letter) => void written(letter);

const drop = (gone: Letter) =>
  batch(() => {
    for (const open of [replies, letters]) open.set(open().filter((letter) => letter !== gone));
  });

/** Puts it away; what was written stays in Drafts. */
export function close(letter: Letter) {
  settle(letter);
  save(letter);
  drop(letter);
  load();
}

const forGood = (draft: Seen) => thrown.delete(draft.id) && attempt(() => engine.discard(draft));

/** Throws a draft away: out of sight now, for good once nobody took it back. */
function throwAway(draft: Seen, takeBack: () => void) {
  const lasts = 6000;
  const gone = setTimeout(() => forGood(draft), lasts);
  thrown.set(draft.id, draft);
  glide();
  load();
  offer(
    t("said.discarded"),
    () => {
      clearTimeout(gone);
      thrown.delete(draft.id);
      batch(takeBack);
    },
    lasts,
  );
}

export function discard(letter: Letter) {
  save(letter);
  const draft = letter.kept();
  const place = letters().includes(letter) ? letters : replies;
  drop(letter);
  if (!draft) return;
  throwAway(draft, () => {
    place.set([...place(), letter]);
    load();
    if (letter.threadId) select(letter.threadId);
  });
}

export const discardDraft = (draft: Draft) =>
  attempt(() => {
    const planned = draft.state === "queued" ? engine.unsend(draft) : null;
    throwAway(planned ?? draft, () => {
      if (planned) engine.send(planned, draft.sendAt);
      load();
      select(conversation()?.thread.id ?? draft.id);
    });
  });

/** Whether it says something to someone. */
export const ready = (letter: Letter) =>
  fields.some((field) => letter[field]().length > 0 || letter.typed[field]().trim() !== "") &&
  (letter.kind === "forward" || letter.files().length > 0 || letter.body().trim() !== "");

/** When a letter leaves, and whether that settles the conversation it is in. */
type Sending = { at?: number; done?: boolean };

export function send(letter: Letter, how?: Sending) {
  if (!ready(letter)) return;
  const stray = settle(letter);
  if (stray) return complain(t("recipient.unknown", { text: stray }));
  try {
    const draft = store(letter);
    drop(letter);
    post(draft, how);
  } catch (error) {
    complain((error as Error).message);
  }
}

/** Sends a stored draft as it was shown, with a moment to take it back. */
export function post(draft: Draft, { at, done }: Sending = {}) {
  let sent: Draft;
  try {
    sent = engine.send(draft, at ?? null).draft;
  } catch (error) {
    load();
    const same = drafts().some(({ version }) => version === draft.version);
    return complain(same ? (error as Error).message : t("said.changed"));
  }
  const filed = done ? put({ to: "done" }) : null;
  glide();
  batch(() => {
    load();
    sought.set(sent.id);
  });
  const back = () =>
    attempt(() => {
      const taken = engine.unsend(sent);
      if (filed) engine.undo(filed);
      glide();
      load();
      write(taken);
    });
  if (at) offer(t("said.scheduled", { time: moment(at, true) }), back);
  else if (settings().undoSendSeconds) {
    offer(t(cutOff() ? "draft.offline" : "said.sending"), back, settings().undoSendSeconds * 1000 - 300);
  }
}

/** Moves the reply out of the conversation into a window. */
export function popOut(letter: Letter) {
  batch(() => {
    drop(letter);
    letters.set([...letters(), letter]);
  });
}

/** Whether a draft did not get through and waits for the user. */
export const stuck = (draft: Draft) => draft.state === "failed" || draft.state === "unsure";

const due = (draft: Draft) => draft.state === "queued" && draft.sendAt! - Date.now() < 60_000;

/** Whether it would leave if there were a connection: to the mail server, or first to the one that sends it. */
export const held = (draft: Draft) =>
  draft.state === "queued" && (draft.error !== null || (due(draft) && cutOff() && following()!.waiting > 0));

/** Whether it is on its way, or about to be. */
export const sending = (draft: Draft) => draft.state === "sending" || (due(draft) && !held(draft));

/** Whether it is out of the user's hands. */
export const sentOff = (draft: Draft) => draft.state === "queued" || draft.state === "sending" || stuck(draft);

/** Keeps what is being written, and does what only waited to be taken back. */
export function tidy() {
  for (const letter of [...replies(), ...letters()]) {
    settle(letter);
    save(letter);
  }
  for (const draft of thrown.values()) forGood(draft);
  load();
}

/** Lets go of what is being written, once the mailbox it is in is closed. */
export const forget = () => batch(() => [replies, letters].forEach((open) => open.set([])));

/** Before the app quits. */
export async function leave() {
  tidy();
  // A server sends by itself, once it has heard of the letter.
  const word = following() ? "said.handing" : drafts().some(sending) ? "said.leaving" : null;
  await (word ? meanwhile(t(word), engine.finish()) : engine.finish());
}

/** Sends what was to leave later. */
export const sendNow = (draft: Draft) => attempt(() => post(engine.unsend(draft)));

/** Opens the writer on a draft: under its conversation, or in a window. */
function write(draft: Draft) {
  if (letters().some((open) => open.kept()?.id === draft.id)) return;
  if (draft.kind === "reply" && draft.threadId) {
    select(draft.threadId);
    if (!replies().some((open) => open.kept()?.id === draft.id)) {
      replies.set([...replies(), letter(draft, draft.threadId)]);
    }
  } else letters.set([...letters(), letter(draft)]);
}

/** Opens a draft where it is written. One that was sent off is only shown, with what can be done about it. */
export const openDraft = (draft: Draft) => (sentOff(draft) ? select(draft.id) : write(draft));

/** Takes a draft into the user's hands, wherever it stood. */
export const edit = (draft: Draft) => attempt(() => write(draft.state === "queued" ? engine.unsend(draft) : draft));

const last = () => conversation()?.messages.findLast((message) => !message.outgoing) ?? conversation()?.messages.at(-1);

export function answer(all: boolean, to: Message | undefined = last()) {
  const open = conversation();
  if (!to || !open) return;
  if (reply()) return reply()!.editor.focus();
  const kept = open.drafts.find((d) => d.kind === "reply" && d.state === "editing" && !thrown.has(d.id));
  replies.set([...replies(), letter(kept ?? engine.reply(to.id, all), open.thread.id)]);
}

export async function forward(message: Message | undefined = conversation()?.messages.at(-1)) {
  if (!message) return;
  try {
    if (message.held !== "whole") await meanwhile(coming(message), engine.download(message.id));
    letters.set([...letters(), letter(engine.forward(message.id))]);
  } catch (error) {
    complain((error as Error).message);
  }
}

export function compose(start: Partial<Write> = {}) {
  const by = accounts().find(({ id }) => id === account()) ?? accounts()[0];
  if (!by) return;
  const blank = { to: [], cc: [], bcc: [], subject: "", body: "", files: [] };
  const from = { accountId: by.id, from: by.email };
  letters.set([...letters(), letter({ ...from, kind: "new", messageId: null, ...blank, ...start })]);
}

/** Starts the letter a `mailto:` link asks for. */
export function composeTo(link: string, start: Partial<Write> = {}) {
  // A plus is a plus there, not a space as on the web.
  const fields = new URLSearchParams(link.replace(/^mailto:([^?]*)\??/i, "to=$1&").replaceAll("+", "%2B"));
  const asked = (field: string) =>
    [...fields]
      .filter(([name]) => name.toLowerCase() === field)
      .map(([, value]) => value)
      .join(",");
  const people = (field: string) =>
    asked(field)
      .split(",")
      .map((address) => ({ name: "", address: address.trim() }))
      .filter((person) => person.address);
  // Plain text, line by line, as Markdown.
  const body = asked("body")
    .replace(/[\\`*_~[<]/g, "\\$&")
    .replace(/\r?\n/g, "  \n");
  compose({
    ...start,
    to: people("to"),
    cc: people("cc"),
    subject: asked("subject") || start.subject || "",
    body: body || start.body || "",
  });
}

onHappened((event) => {
  // The letter stays in view as what it has become.
  if (event.type === "sent" && selected() === event.draftId) select(event.threadId);
  if (event.type === "notSent") {
    load();
    complain(explain(event.error));
  }
});
