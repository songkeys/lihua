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
import { complain, toast } from "../ui/Toast";
import { type Draft, type DraftFile, engine, type Message, type Person, type Write } from "./native";
import {
  account,
  accounts,
  attempt,
  conversation,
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
import { explain, moment } from "./text";

export type Letter = {
  kind: Write["kind"];
  messageId: string | null;
  /** The conversation it is a reply in. */
  threadId: string | null;
  /** The stored draft, once there is one. */
  id: Signal<string | null>;
  /** The agent that wrote it first. */
  agent: string | null;
  accountId: Signal<string>;
  to: Signal<Person[]>;
  cc: Signal<Person[]>;
  bcc: Signal<Person[]>;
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
    id: signal("id" in from ? from.id : null),
    agent: "agent" in from ? from.agent : null,
    accountId: signal(from.accountId),
    to: signal(from.to),
    cc: signal(from.cc),
    bcc: signal(from.bcc),
    subject: signal(from.subject),
    editor: editing(from.body),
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

/** Writes the draft. Its files are copied into it then, so from here on it names the copies. */
function store(letter: Letter) {
  const { id, files } = engine.write(letter.id(), written(letter));
  batch(() => {
    letter.id.set(id);
    letter.files.set(files);
  });
  letter.saved = JSON.stringify(written(letter));
  return id;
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
  save(letter);
  drop(letter);
  load();
}

/** Throws a draft away: out of sight now, for good once nobody took it back. */
function throwAway(id: string, takeBack: () => void) {
  const lasts = 6000;
  const gone = setTimeout(() => engine.discard(id), lasts);
  thrown.add(id);
  load();
  offer(
    t("said.discarded"),
    () => {
      clearTimeout(gone);
      thrown.delete(id);
      batch(takeBack);
    },
    lasts,
  );
}

export function discard(letter: Letter) {
  save(letter);
  const id = letter.id();
  const place = letters().includes(letter) ? letters : replies;
  drop(letter);
  if (!id) return;
  throwAway(id, () => {
    place.set([...place(), letter]);
    load();
    if (letter.threadId) select(letter.threadId);
  });
}

export const discardDraft = (draft: Draft) =>
  attempt(() => {
    const planned = draft.state === "queued";
    if (planned) engine.unsend(draft.id);
    throwAway(draft.id, () => {
      if (planned) engine.send(draft.id, draft.sendAt);
      load();
      select(conversation()?.thread.id ?? draft.id);
    });
  });

/** Whether it says something to someone. */
export const ready = (letter: Letter) =>
  letter.to().length + letter.cc().length + letter.bcc().length > 0 &&
  (letter.kind === "forward" || letter.files().length > 0 || letter.body().trim() !== "");

/** When a letter leaves, and whether that settles the conversation it is in. */
type Sending = { at?: number; done?: boolean };

export function send(letter: Letter, how?: Sending) {
  if (!ready(letter)) return;
  try {
    const id = store(letter);
    drop(letter);
    post(id, how);
  } catch (error) {
    complain((error as Error).message);
  }
}

/** Sends a stored draft, with a moment to take it back. */
export function post(id: string, { at, done }: Sending = {}) {
  engine.send(id, at ?? null);
  const filed = done ? put({ to: "done" }) : null;
  batch(() => {
    load();
    sought.set(id);
  });
  const back = () => {
    const draft = engine.unsend(id);
    if (filed) engine.undo(filed);
    load();
    write(draft);
  };
  if (at) offer(t("said.scheduled", { time: moment(at, true) }), back);
  else if (settings().undoSendSeconds) offer(t("said.sending"), back, settings().undoSendSeconds * 1000 - 300);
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

/** Whether it is on its way, or about to be. One that waits for its time or for a connection is not. */
export const sending = (draft: Draft) =>
  draft.state === "sending" || (draft.state === "queued" && !draft.error && draft.sendAt! - Date.now() < 60_000);

/** Whether it is out of the user's hands. */
export const sentOff = (draft: Draft) => draft.state === "queued" || draft.state === "sending" || stuck(draft);

/** Sends what was to leave later. */
export const sendNow = ({ id }: Draft) =>
  attempt(() => {
    engine.unsend(id);
    post(id);
  });

/** Opens the writer on a draft: under its conversation, or in a window. */
function write(draft: Draft) {
  if (letters().some((open) => open.id() === draft.id)) return;
  if (draft.kind === "reply" && draft.threadId) {
    select(draft.threadId);
    if (!replies().some((open) => open.id() === draft.id)) {
      replies.set([...replies(), letter(draft, draft.threadId)]);
    }
  } else letters.set([...letters(), letter(draft)]);
}

/** Opens a draft where it is written. One that was sent off is only shown, with what can be done about it. */
export const openDraft = (draft: Draft) => (sentOff(draft) ? select(draft.id) : write(draft));

/** Takes a draft into the user's hands, wherever it stood. */
export const edit = (draft: Draft) => attempt(() => write(draft.state === "queued" ? engine.unsend(draft.id) : draft));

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
    if (message.partial) {
      toast(t("rest.coming"));
      await engine.download(message.id);
    }
    letters.set([...letters(), letter(engine.forward(message.id))]);
  } catch (error) {
    complain((error as Error).message);
  }
}

export function compose(start: Partial<Write> = {}) {
  const accountId = account() ?? accounts()[0]?.id;
  if (!accountId) return;
  const blank = { to: [], cc: [], bcc: [], subject: "", body: "", files: [] };
  letters.set([...letters(), letter({ accountId, kind: "new", messageId: null, ...blank, ...start })]);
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
