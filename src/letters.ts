// Letters being written: beside the letter they go with, by themselves on the desk, or in a window of their own.
// A letter is saved as a draft while it is written.
import { batch, effect, Keyboard, type Signal, signal, untracked } from "nsh";
import {
  Bold,
  command,
  createRichEditor,
  focus,
  HardBreak,
  insertContent,
  Italic,
  link,
  markdown,
  type RichEditorSession,
  scrollIntoView,
  setTextSelection,
  StarterKit,
  Strike,
  TableKit,
} from "nsh/base";
import { Window, windows } from "nsh/desktop";
import { t } from "nsh/i18n";
import { Pictures } from "../components/Placed";
import { complain, meanwhile, toast } from "../ui/Toast";
import type { IconName } from "../ui/icons";
import { touch } from "../ui/touch";
import { left } from "./counting";
import {
  type Answer,
  type Conversation,
  type Draft,
  type DraftFile,
  engine,
  type Message,
  type Person,
  type Problem,
  type Seen,
  type Write,
} from "./native";
import {
  account,
  accountOf,
  accounts,
  amongDrafts,
  asks,
  attempt,
  attend,
  catchUp,
  conversation,
  coverWith,
  cutOff,
  drafts,
  following,
  fly,
  flyBack,
  glide,
  go,
  goingOn,
  goingThrough,
  inList,
  isOn,
  isUser,
  type Leaving,
  leaving,
  load,
  loads,
  mailbox,
  MAIN,
  offer,
  onceThere,
  onHappened,
  type Open,
  openApart,
  page,
  pulled,
  put,
  remains,
  rows,
  select,
  selected,
  settings,
  shut,
  type Spot,
  showing,
  spotOf,
  type Stop,
  strange,
  stuck,
  takenOut,
  thrown,
  waiting,
} from "./mail";
import { attached, keep, naming, shown } from "./placed";
import { assistant, coming, explain, human, moment, nameOf, offline, people, spaced } from "./text";
import { nameFor, showMain } from "./windows";

const fields = ["to", "cc", "bcc"] as const;
export type Field = (typeof fields)[number];

/** What somebody writes on: a letter, or a signature. */
export type Pad = {
  /** Where it is written, and what it says there as Markdown. */
  editor: RichEditorSession;
  body: Signal<string>;
  /** The files beside it, if there can be any. The text shows others, or some of these again: it has the last word. */
  files?: Signal<DraftFile[]>;
  /** Takes files in as soon as all are copied. Of those that are to go `intoText` only pictures do. */
  take: (copies: Promise<DraftFile | undefined>[], intoText?: boolean) => Promise<void>;
};

/** Where a letter is written: beside the one it goes with, by itself on the desk, or in a window of its own. */
type Place = "beside" | "desk" | "window";

export type Letter = Record<Field, Signal<Person[]>> &
  Pad & {
    /** The name of the window it lies in, once it has one. */
    id: string;
    place: Signal<Place>;
    kind: Signal<Write["kind"]>;
    /** The letter that it has under it when it goes out: what it answers or passes on. */
    messageId: string | null;
    /** The conversation it lies beside. */
    threadId: string | null;
    /** The draft it is kept as, once there is one. */
    kept: Signal<Seen | null>;
    /** The version of that it was taken out as. */
    found: string | null;
    /** The agent that wrote it first. */
    agent: string | null;
    accountId: Signal<string>;
    /** Which of the account's addresses it goes out from. */
    from: Signal<string>;
    /** Whether that follows from whom it goes to: for a new letter, until the user picks an address. */
    anyone: boolean;
    /** What is typed after the people in a field and is nobody yet. */
    typed: Record<Field, Signal<string>>;
    subject: Signal<string>;
    files: Signal<DraftFile[]>;
    /** The id of the signature that was picked for it, or `""` for none. With `null` it ends as its account has it. */
    signature: Signal<string | null>;
    /** What it says to the meeting that the letter it answers is about. */
    answer: Answer | null;
    /** When the user is reminded of it if nobody has answered. */
    remindAt: Signal<number | null>;
    /** How many files are still on their way into it. */
    coming: Signal<number>;
    /** What it lacked when it was to be sent, and the same until that is there. */
    lacked: Signal<Lack | null>;
    lacks: () => Lack | null;
    /** What the store has, to tell whether there is anything to save. */
    saved: string;
    /** When it was to leave, if it was only taken out again to be written on. */
    planned: number | null;
    /** Whether it was thrown away. A file that is still on its way does not bring it back. */
    gone: boolean;
  };

/** What a letter goes nowhere without, and then what is only likely to be missed. */
type Lack = "people" | "address" | "words" | "coming" | "subject" | "file";

/** Every letter that is being written. */
const begun = signal<Letter[]>([]);
/** The one beside a conversation there: in the window that has it to itself, or else in the main one. */
export const beside = (threadId: string, at = spotOf(threadId)) =>
  (at === spotOf(threadId) && begun().find((letter) => letter.place() === "beside" && letter.threadId === threadId)) ||
  null;
export const onDesk = () => begun().find((letter) => letter.place() === "desk") ?? null;
coverWith(onDesk);
export const inWindows = () => begun().filter((letter) => letter.place() === "window");
/** Those that lie on the desk by themselves: the ones that leave it, and the one that is written there. */
export const alone = () => [
  ...leaving().flatMap(({ letter, sheet }) => (letter && !sheet ? [letter] : [])),
  ...(onDesk() ? [onDesk()!] : []),
];
/** Whether it lies beside what it answers. One that was begun in another mail program may answer what is not here. */
export const isAnswer = ({ kind, threadId }: Letter) => kind() === "reply" && threadId !== null;
/** Whether a row is the one that lies on top. Among the drafts that may be one that is written on the desk. */
export function isUp(row: Stop) {
  const written = amongDrafts() && onDesk()?.kept()?.id;
  return written ? row.id === written : isOn(row);
}
/** The one there that the keys are for. */
export const writing = (at: Spot) =>
  (at === MAIN ? onDesk() : null) ?? (at.open() ? beside(at.open()!.thread.id, at) : null);

/** Leaves it to `markdown` to read what is typed: by the rules of the kit "10 * 20 * 30" has italics in it. */
const unread = { addInputRules: () => [], addPasteRules: () => [] };

/** Offers what Markdown can say, since that is how drafts are kept. */
export function editing(body: string) {
  const editor = createRichEditor({
    content: body,
    format: "markdown",
    extensions: [
      StarterKit.configure({
        bold: false,
        italic: false,
        strike: false,
        underline: false,
        highlight: false,
        subscript: false,
        superscript: false,
        textStyle: false,
        textAlign: false,
        image: false,
        typography: false,
        // One can write on under a picture or a table.
        trailingNode: { notAfter: ["heading", "bulletList", "orderedList", "taskList", "blockquote"] },
        hardBreak: false,
      }),
      Bold.extend(unread),
      Italic.extend(unread),
      Strike.extend(unread),
      Pictures,
      TableKit,
      // Without its other key, which sends.
      HardBreak.extend({ addKeyboardShortcuts: () => ({ "Shift-Enter": command("setHardBreak") }) }),
    ],
    plugins: [link({ defaultProtocol: "https" }), markdown()],
  });
  // An unfinished letter goes on where it stopped. At a picture there is a line for that only after the first time.
  editor.run(focus("end"));
  editor.run(focus("end"));
  return editor;
}

function letter(from: Write | Draft, threadId: string | null = null, planned: number | null = null): Letter {
  keep(from.files);
  const letter: Letter = {
    id: "",
    place: signal<Place>(threadId ? "beside" : "desk"),
    kind: signal(from.kind),
    messageId: from.messageId,
    threadId,
    kept: signal("id" in from ? from : null),
    found: "version" in from ? from.version : null,
    agent: "agent" in from ? from.agent : null,
    accountId: signal(from.accountId),
    from: signal(from.from),
    anyone: from.kind === "new" && !("id" in from) && !account(),
    to: signal(from.to),
    cc: signal(from.cc),
    bcc: signal(from.bcc),
    typed: { to: signal(""), cc: signal(""), bcc: signal("") },
    subject: signal(from.subject),
    editor: editing(from.body),
    body: signal(from.body),
    files: signal(attached(from)),
    take: (copies, intoText) => fill(letter, copies, intoText),
    signature: signal(from.signature),
    answer: from.answer,
    remindAt: signal(from.remindAt),
    coming: signal(0),
    lacked: signal<Lack | null>(null),
    lacks: () => lacking(letter).find((one) => one === letter.lacked()) ?? null,
    saved: "",
    planned,
    gone: false,
  };
  letter.saved = JSON.stringify(words(letter));
  return letter;
}

const ADDRESS = /^[^\s@<>,;]+@[^\s@<>,;.]+(\.[^\s@<>,;.]+)+$/;

/** An address as people write them: `tom@pens.example`, `Tom Whitfield <tom@pens.example>`, or at the end of a sentence, Chinese ones too. */
export function person(text: string): Person | null {
  const [, name = "", written = text] = text.match(/^\s*"?(.*?)"?\s*<(.+)>\s*$/) ?? [];
  const address = written.trim().toLowerCase().replaceAll("。", ".").replace(/\.$/, "");
  return ADDRESS.test(address) ? { name, address } : null;
}

/** Puts someone on a letter, once. The first one it goes to gets it from the address they know the user by. */
export function enter(letter: Letter, field: Field, who: Person) {
  const people = letter[field];
  if (people().some(({ address }) => address === who.address)) return;
  if (letter.anyone && !fields.some((one) => letter[one]().length)) {
    const [accountId, address] = engine.knownTo(who.address) ?? [];
    if (accountId && address) {
      letter.accountId.set(accountId);
      letter.from.set(address);
    }
  }
  people.set([...people(), who]);
}

/** Enters the addresses that were typed and left at that. */
function settle(letter: Letter) {
  for (const field of fields) {
    const who = person(letter.typed[field]());
    if (!who) continue;
    enter(letter, field, who);
    letter.typed[field].set("");
  }
}

/** The files that go along beside the text of a letter, and all that it takes with it. */
export const along = ({ body, files }: Letter) => attached({ body: body(), files: files() });
export const taking = (letter: Letter) => [...along(letter), ...shown(letter.body())];

const words = (letter: Letter): Write => ({
  accountId: letter.accountId(),
  kind: letter.kind(),
  messageId: letter.messageId,
  from: letter.from(),
  to: letter.to(),
  cc: letter.cc(),
  bcc: letter.bcc(),
  subject: letter.subject(),
  body: letter.body(),
  files: taking(letter),
  signature: letter.signature(),
  answer: letter.answer,
  remindAt: letter.remindAt(),
});

/** Writes the draft. */
function store(letter: Letter) {
  const draft = engine.write(letter.kept()?.version ?? null, words(letter));
  letter.kept.set(draft);
  letter.saved = JSON.stringify(words(letter));
  return draft;
}

/** Keeps what changed. Gives whether all of it is kept that is to be. */
export function save(letter: Letter) {
  if (letter.gone || JSON.stringify(words(letter)) === letter.saved) return true;
  try {
    store(letter);
    return true;
  } catch (error) {
    complain((error as Error).message);
    return false;
  }
}

/** Reads all of a letter, so an effect that calls it runs again at every change. */
save.watch = (letter: Letter) => void words(letter);

/** Whether nothing was written on it since it was kept. */
const untouched = (letter: Letter) =>
  !letter.coming() &&
  !fields.some((field) => letter.typed[field]().trim()) &&
  JSON.stringify(words(letter)) === letter.saved;

/** Has whoever writes on go on at the end. */
export const toEnd = ({ editor }: Letter) => editor.run(setTextSelection(editor.characters("nodeSize")));

/** Has it say what its draft says by now. */
function renew(letter: Letter, draft: Draft) {
  const { editor } = letter;
  letter.messageId = draft.messageId;
  keep(draft.files);
  batch(() => {
    letter.kind.set(draft.kind);
    letter.accountId.set(draft.accountId);
    letter.from.set(draft.from);
    for (const field of fields) letter[field].set(draft[field]);
    letter.subject.set(draft.subject);
    letter.files.set(attached(draft));
    letter.signature.set(draft.signature);
    letter.remindAt.set(draft.remindAt);
    editor.setContent(draft.body, "markdown");
    // The keyboard stays with whatever has it.
    toEnd(letter);
    letter.body.set(editor.getMarkdown().trimEnd());
    letter.kept.set(draft);
  });
  letter.found = draft.version;
  letter.saved = JSON.stringify(words(letter));
}

/**
 * Has what lies open follow its draft, which the user may change or send in another mail program or on another device.
 * What was written on it here since then stays, and becomes a draft of its own.
 */
export const followDrafts = () =>
  effect(() => {
    const now = drafts();
    untracked(() => {
      for (const letter of begun()) {
        const kept = letter.kept();
        const draft = now.find(({ id }) => id === kept?.id);
        if (!kept || draft?.version === kept.version || !untouched(letter)) continue;
        if (draft && !sentOff(draft)) renew(letter, draft);
        else {
          glide();
          drop(letter);
          toast(t("said.elsewhere"));
        }
      }
    });
  });

/** Letters that files are still on their way into. Put away meanwhile and taken out again, each is still the same one. */
const filling = new Set<Letter>();

/** Where pictures were just put above the cursor, as long as it is not known how much room they take. */
const placing = new Set<Pad["editor"]>();
/** Brings the cursor back into view once that is known. */
export const follow = (editor: Pad["editor"]) => placing.delete(editor) && editor.run(scrollIntoView());

/** Puts pictures into a text, where the cursor is, which goes on after them. At first none is wider than `most`. */
export function place({ editor, body }: Pad, pictures: DraftFile[], most = Infinity) {
  const image = ({ id, name, picture }: DraftFile) => ({
    type: "image",
    attrs: { src: naming(id, Math.min(picture![0], most)), alt: name },
  });
  placing.add(editor);
  editor.run(insertContent([...pictures.map(image), { type: "paragraph" }]));
  // What is not on the screen does not tell of it.
  body.set(editor.getMarkdown().trimEnd());
}

/** Puts files in a letter as soon as all are copied. It waits for them, or gets them where it is kept. */
async function fill(letter: Letter, copies: Promise<DraftFile | undefined>[], intoText = false) {
  const { files, coming, kept } = letter;
  glide();
  coming.update((n) => n + copies.length);
  filling.add(letter);
  const there = (await Promise.all(copies)).filter((copy) => copy !== undefined);
  const pictures = intoText ? there.filter(({ picture }) => picture) : [];
  keep(there);
  glide();
  batch(() => {
    files.set([...files(), ...there.filter((file) => !pictures.includes(file))]);
    if (pictures.length) place(letter, pictures);
    coming.update((n) => n - copies.length);
  });
  if (!coming()) filling.delete(letter);
  if (!thrown.has(kept()?.id ?? "")) save(letter);
}

/** Goes on with what is kept of a letter. */
function again(draft: Draft, threadId: string | null = null, planned: number | null = null) {
  const same = [...filling].find((one) => one.kept()?.id === draft.id);
  same?.place.set(threadId ? "beside" : "desk");
  return same ?? letter(draft, threadId, planned);
}

/** A time, as long as it is still to come. */
export const ahead = (at: number | null) => (at && at > Date.now() ? at : undefined);

/** When a letter is still to leave that was taken out again to be written on. */
export const plan = ({ planned }: Letter) => ahead(planned);

/** Has the user reminded of a letter if nobody has answered it by then, which is after it has left. */
export function remind(letter: Letter, at: number) {
  if (at <= (plan(letter) ?? 0)) return complain(t("remind.early"));
  letter.remindAt.set(at);
}

/** Has it leave then, if it has all it takes. Gives whether it does. */
const replan = (letter: Letter) =>
  plan(letter) !== undefined && ready(letter) && attempt(() => engine.send(letter.kept()!, plan(letter)!));

/** Lets go of a letter: whatever is still seen of it can no longer be written on. */
function drop(gone: Letter) {
  Keyboard.dismiss();
  begun.set(begun().filter((letter) => letter !== gone));
}

/** Whether nothing was said yet in an answer. What it is about, and to whom, was there before. */
const unsaid = (letter: Letter) =>
  letter.kind() === "reply" && !letter.body().trim() && !letter.files().length && !letter.coming();

/** Puts it away; what was written stays in Drafts. Gives whether it is: one that cannot be kept stays where it lies. */
export function close(letter: Letter) {
  // One that was only looked at stays as it was: another mail program may have begun it.
  const asFound = letter.kept()?.version === letter.found && untouched(letter);
  if (unsaid(letter) && !asFound) return leaveUnsaid(letter);
  settle(letter);
  if (!save(letter)) return false;
  const leaves = replan(letter);
  const kept = letter.kept()?.id;
  const draft = () => drafts().find(({ id }) => id === kept);
  // An answer is still seen under the letter it is for, and one from Drafts goes back there.
  const under = isAnswer(letter) && letter.place() === "beside" && showing(letter.threadId).length > 0;
  const away = kept && !under && page() !== "drafts";
  batch(() => {
    drop(letter);
    load();
    if (away && letter.place() === "desk" && draft()) fly({ id: kept, draft: draft(), letter, to: "drafts" });
  });
  const goOn = { label: t("draft.goOn"), run: () => draft() && edit(draft()!) };
  const say = () => (leaves && draft() ? toast(scheduled(draft()!)) : toast(t("said.kept"), goOn));
  // It may have been taken up again meanwhile.
  if (away) onceThere(() => draft() && !writtenOn(draft()!) && say());
  return true;
}

/** Nothing is kept of an answer that says nothing. */
function leaveUnsaid(letter: Letter) {
  const kept = letter.kept();
  letter.gone = true;
  batch(() => {
    drop(letter);
    if (kept) attempt(() => engine.discard(kept));
  });
  return true;
}

/**
 * Puts away what lies on the desk by itself, for something else to be written there. Gives whether there is room now. In a
 * window that a conversation has to itself there always is.
 */
const makeRoom = (at = MAIN) => at !== MAIN || !onDesk() || close(onDesk()!);

/** Lays a letter on the desk to write it, in the place of the one that may lie there. */
function lay(letter: Letter) {
  batch(() => {
    if (!makeRoom()) return;
    if (page() === "activity") go("inbox");
    begun.set([...begun(), letter]);
  });
  showMain();
}

/**
 * Lets a letter go from where it lies: by itself on the desk, if it is what was `open`, or beside the one that is. Gives
 * its way back. From any other window it is just gone.
 */
function off(what: Leaving, open = selected()) {
  const { id, to, letter, draft } = what;
  const place = letter?.place() ?? lies(draft!);
  const { threadId } = (letter ?? draft)!;
  const seen = place === "desk" && (letter !== undefined || open === id);
  if (seen) fly(what);
  else if (place === "beside" && spotOf(threadId) === MAIN && conversation()?.thread.id === threadId)
    fly({ ...what, sheet: takeSheet(threadId!) });
  // Beside a letter it comes out from under that again.
  return () => seen && flyBack([id], to);
}

/** Remembers what lies among the drafts before one is thrown away, for the next one to be open afterwards. */
function nextDraft() {
  const goOn = goingOn();
  return (draft: Pick<Draft, "id" | "threadId">) => amongDrafts() && goOn(new Set([draft.id, draft.threadId ?? ""]));
}

const forGood = (draft: Seen) => thrown.delete(draft.id) && attempt(() => engine.discard(draft));

/** Throws a draft away, as it is written or as it is stored: off the desk now, for good once nobody took it back. */
function throwAway(draft: Seen, how: { letter: Letter } | { draft: Draft }, takeBack: () => void) {
  const lasts = 10_000;
  const gone = setTimeout(() => forGood(draft), lasts);
  thrown.set(draft.id, draft);
  glide(0);
  const goOn = nextDraft();
  const back = batch(() => {
    const back = off({ id: draft.id, to: "gone", ...how });
    if ("letter" in how) drop(how.letter);
    load();
    goOn({ id: draft.id, threadId: ("letter" in how ? how.letter : how.draft).threadId });
    return back;
  });
  offer(
    t("said.discarded"),
    () => {
      clearTimeout(gone);
      thrown.delete(draft.id);
      glide(0);
      batch(() => {
        leaving.set([]);
        back();
        takeBack();
      });
    },
    { lasts },
  );
}

export function discard(letter: Letter) {
  save(letter);
  const draft = letter.kept();
  letter.gone = true;
  if (!draft) return drop(letter);
  throwAway(draft, { letter }, () => {
    letter.gone = false;
    if (letter.place() === "desk") lay(letter);
    else if (letter.place() === "window") popOut(letter);
    else if (turnTo(letter.threadId!)) add(letter);
    load();
  });
}

const discardDraft = (draft: Draft) =>
  attempt(() => {
    // What an assistant was sending comes back as a draft only: whoever threw it away did not want it to leave.
    const counted = left(draft) !== null;
    const planned = draft.state === "queued" ? engine.unsend(draft) : null;
    const open = selected();
    throwAway(planned ?? draft, { draft }, () => {
      if (planned && !counted) engine.send(planned, draft.sendAt);
      load();
      if (open === under(draft) && inList(open)) select(open);
    });
  });

/** What is typed for a person and is none. */
export const stray = (letter: Letter) =>
  fields.map((field) => letter.typed[field]().trim()).find((text) => text && !person(text));

/** What it still takes before a letter goes, first things first. */
export function lacking(letter: Letter): Lack[] {
  const all: Record<Lack, boolean> = {
    people: !fields.some((field) => letter[field]().length || letter.typed[field]().trim()),
    address: stray(letter) !== undefined,
    words:
      letter.kind() !== "forward" &&
      !letter.files().length &&
      !letter.coming() &&
      !letter.body().trim() &&
      // An input method puts its words there once it is done with them.
      !letter.editor.composing,
    coming: letter.coming() > 0,
    subject: letter.kind() === "new" && !letter.subject().trim(),
    file: !taking(letter).length && !letter.coming() && /附件|\battach(ed|ment)/i.test(letter.body()),
  };
  return (Object.keys(all) as Lack[]).filter((one) => all[one]);
}

/** Whether a letter that lacks this can go all the same, once the user was asked about it. */
export const optional = (lack: Lack | null) => lack === "subject" || lack === "file";

/** Whether a letter has all that it goes nowhere without. */
export const ready = (letter: Letter) => !lacking(letter).some((one) => !optional(one));

/** Whether a letter may go as it is. What it lacks is asked for, and what it can do without only once. */
export function complete(letter: Letter) {
  const lacks = lacking(letter);
  const next = lacks.find((one) => !optional(one)) ?? lacks[lacks.indexOf(letter.lacks()!) + 1];
  if (next && next !== letter.lacks()) glide();
  letter.lacked.set(next ?? null);
  return !next;
}

/**
 * When a letter leaves, and when it was to; whether that settles the conversation it is in; how it lies there to be
 * written.
 */
type Sending = { at?: number; was?: number | null; done?: boolean; letter?: Letter };

export function send(letter: Letter, { at = Date.now(), done }: Sending = {}) {
  settle(letter);
  if (at >= (ahead(letter.remindAt()) ?? Infinity)) return complain(t("remind.early"));
  try {
    const draft = store(letter);
    batch(() => {
      drop(letter);
      post(draft, { at, done, letter });
    });
  } catch (error) {
    complain((error as Error).message);
  }
}

/** Letters the user sent just now and wants to hear of, and whom they go to. */
const going = new Map<string, string>();

/**
 * The conversation that something is written to, as it is now. It lies open, unless the letter has a window of its own.
 */
export function about(threadId: string | null): Conversation | null {
  const [at] = showing(threadId);
  if (at) return at.open();
  loads();
  try {
    return threadId ? engine.thread(threadId) : null;
  } catch {
    // It may be gone by now.
    return null;
  }
}

/** The letter that something answers. */
export const answered = ({ threadId, messageId }: Pick<Letter, "threadId" | "messageId">) =>
  about(threadId)?.messages.find(({ id }) => id === messageId);

/** Those of these people who are not on a letter that is answered: their names alone could pass for somebody else's. */
export function newcomers(them: Person[], letter?: Message) {
  const known = letter ? [letter.from, ...letter.to, ...letter.cc].map(({ address }) => address) : [];
  return them.filter(({ address }) => !known.includes(address));
}

/**
 * Those whom an answer goes to as well, if nothing on the letter tells them that the user got it: it names no address of
 * theirs, as with a blind copy, and came over no list.
 */
export function unaware(letter: Letter, original?: Message) {
  if (letter.kind() !== "reply" || !original || original.outgoing || original.unsubscribe) return [];
  const on = [...original.to, ...original.cc].map(({ address }) => address);
  if (on.some(isUser)) return [];
  const authors = [original.from, ...original.replyTo].map(({ address }) => address);
  return fields.flatMap((field) =>
    letter[field]().filter(({ address }) => on.includes(address) && !authors.includes(address)),
  );
}

/** Takes people off a letter. */
export const takeOff = (letter: Letter, them: Person[]) =>
  batch(() => fields.forEach((field) => letter[field].set(letter[field]().filter((who) => !them.includes(who)))));

/** Whom a letter goes to, in a sentence about it. */
export const goesTo = (draft: Draft) => people([...draft.to, ...draft.cc, ...draft.bcc].map(nameOf));

/** How a letter stands that is not there yet, over its words. */
export function standing(draft: Draft): { icon: IconName; text: string; bad?: boolean } {
  const { state, agent, error, sendAt, updatedAt } = draft;
  const by = { agent: assistant(agent) };
  if (state === "waiting") return { icon: "bot", text: t("draft.waits", by) };
  if (state === "declined") return { icon: "refresh-cw", text: t("draft.declined", by) };
  if (stuck(draft)) return { icon: "circle-alert", text: t(`draft.${state as "failed" | "unsure"}`), bad: true };
  if (state === "editing") return { icon: "file-pen", text: `${t("draft")}　${moment(updatedAt)}` };
  if (sending(draft)) return { icon: "send", text: t("draft.sending") };
  const time = left(draft);
  if (time) return { icon: "bot", text: t("draft.counts", { ...by, time }) };
  return { icon: "clock", text: error ? t("draft.offline") : t("draft.queued", { time: moment(sendAt!, true) }) };
}

/** Why a letter did not get through, in plain words, and what to know before it is sent again. */
export function why({ state, error }: Draft) {
  const reason = error && (plain(error) ? explain(error) : t("draft.refused"));
  return [reason, state === "unsure" && t("draft.unsure.note")].filter(Boolean) as string[];
}

/** Whether something can be said of it that is not only what the server said. */
export const plain = ({ kind }: Problem) => kind !== "refused" && kind !== "other";

/** That a letter was not sent, or that nobody knows whether it was. */
export const failure = (draft: Draft) =>
  spaced(t(draft.state === "unsure" ? "said.unsure" : "said.notSent", { name: goesTo(draft) }));

/** How many blue sheets were used up beside each letter. */
const used = new Map<string, number>();
/** The blue sheet that lies beside a letter. What is sent takes it along, and from then on there is another. */
export const sheetOf = (threadId: string) => `${threadId} sheet ${used.get(threadId) ?? 0}`;
function takeSheet(threadId: string) {
  const sheet = sheetOf(threadId);
  used.set(threadId, (used.get(threadId) ?? 0) + 1);
  return sheet;
}

/** Where a stored draft lies to be read: an answer beside what it answers, the others by themselves. */
const lies = (draft: Draft): Place => (draft.kind === "reply" && draft.threadId ? "beside" : "desk");
/** What is open then. */
const under = (draft: Draft) => (lies(draft) === "beside" ? draft.threadId! : draft.id);

/** That a letter leaves later, and when. */
const scheduled = (draft: Draft) =>
  spaced(t("said.scheduled", { name: goesTo(draft), time: moment(draft.sendAt!, true) }));

/** Sends a stored draft as it was shown, at the time it was written for if there is one, with a moment to take it back. */
export function post(draft: Draft, { at, was, done, letter }: Sending = {}) {
  let sent: Draft;
  try {
    sent = engine.send(draft, at ?? null);
  } catch (error) {
    load();
    const same = drafts().some(({ version }) => version === draft.version);
    return complain(same ? (error as Error).message : t("said.changed.unsent"));
  }
  const planned = !due(sent);
  /** Whether it was written in a window of its own: what is open elsewhere has nothing to do with it then. */
  const apart = letter?.place() === "window";
  const spot = spotOf(draft.threadId);
  const through = goingThrough() && !apart && spot === MAIN;
  const open = conversation()?.thread.id;
  const its = draft.kind === "reply" ? about(draft.threadId)?.thread : undefined;
  const to = planned ? "drafts" : "away";
  // With a reminder, what it answers waits in Later from now on.
  const remindAt = !planned && its && ahead(draft.remindAt);
  const goes = remindAt ? ({ to: "later", until: remindAt } as const) : done ? ({ to: "done" } as const) : null;
  const flies = goes !== null && !remains(goes.to);
  let filed: string | null = null;
  const home = batch(() => {
    // It leaves as it lies there, and the letter it answers goes its own way, unless there is another one now.
    const home = off({ id: sent.id, to, draft, letter, paid: true });
    const there = its ? showing(its.id) : [];
    if (goes && its && !(there.length ? there.filter(catchUp).length : its.unread)) filed = put(goes, [its]);
    else glide(0);
    load();
    if (selected() === sent.id) select(null);
    else if (!apart) for (const { pulled } of showing(draft.threadId)) pulled.set(false);
    if (through) goThrough();
    return home;
  });
  const back = () =>
    attempt(() => {
      going.delete(sent.id);
      const taken = engine.unsend(sent);
      if (filed) engine.undo(filed);
      glide(0);
      batch(() => {
        const reopens = filed && open === draft.threadId;
        if (reopens && flies) flyBack([open!], goes.to);
        home();
        leaving.set([]);
        if (was) engine.send(taken, was);
        load();
        // The window of the conversation went with that.
        if (filed && spot !== MAIN) openApart(draft.threadId!, { at: spot.open()!.main.id });
        if (was) return show(draft, spotOf(draft.threadId));
        if (!apart) return write(taken);
        if (reopens) select(open!);
        popOut(again(taken, draft.threadId));
      });
    });
  if (planned) return offer(scheduled(sent), back);
  const name = goesTo(sent);
  going.set(sent.id, name);
  const error = accountOf(sent.accountId)?.error;
  if (cutOff() || (error && offline(error))) return offer(spaced(t("said.held", { name })), back);
  const lasts = settings().undoSendSeconds * 1000 - 300;
  if (lasts < 0) return;
  const until = Date.now() + lasts;
  const left = () => Math.max(1, Math.ceil((until - Date.now()) / 1000));
  offer(() => spaced(t("said.sending", { name, seconds: left() })), back, { lasts });
}

/** Gives a letter that is written a window of its own. */
export function popOut(letter: Letter) {
  letter.id = nameFor(
    "letter",
    inWindows().map(({ id }) => id),
  );
  batch(() => {
    letter.place.set("window");
    if (!begun().includes(letter)) begun.set([...begun(), letter]);
  });
}

/**
 * The way to a window of its own for what is written there, or else for what lies open beside the list. There is none for
 * a letter that has one, or while nothing lies there.
 */
export function intoWindow(at: Spot): (() => void) | null {
  const letter = writing(at);
  if (letter) return () => popOut(letter);
  if (at !== MAIN) return null;
  const open = conversation();
  if (open) return () => openApart(open.thread.id, { at: open.main.id, out: pulled() });
  const draft = drafts().find(({ id }) => id === selected());
  return draft && !takenOut(draft) ? () => popOut(again(draft)) : null;
}

/** Closes the window of a conversation. What is written there is kept, or goes on in the main window if it cannot be. */
export function closeApart(at: Spot) {
  const letter = writing(at);
  const { id } = at.open()!.thread;
  shut((one) => one === at);
  if (letter && !close(letter)) select(id);
}

const due = (draft: Draft) => draft.state === "queued" && draft.sendAt! - Date.now() < 60_000;
/** The time at which one is to leave that is not about to. */
const plannedAt = (draft: Draft) => (due(draft) ? null : draft.sendAt);

/** Whether it would leave if there were a connection: to the mail server, or first to the one that sends it. */
const held = (draft: Draft) =>
  draft.state === "queued" && (draft.error !== null || (due(draft) && cutOff() && following()!.waiting > 0));

/** Whether it is on its way, or about to be. What an assistant sends is so once its minute is over. */
export const sending = (draft: Draft) => draft.state === "sending" || (due(draft) && !held(draft) && !left(draft));

/** Whether it is out of the user's hands. */
export const sentOff = (draft: Draft) => draft.state === "queued" || draft.state === "sending" || stuck(draft);

/** Keeps what is being written, and does what only waited to be taken back. */
export function tidy() {
  for (const letter of begun()) {
    settle(letter);
    if (save(letter)) replan(letter);
  }
  for (const draft of thrown.values()) forGood(draft);
  load();
}

/** Lets go of what is being written, once the mailbox it is in is closed. */
export const forget = () => begun.set([]);

/** Before the app quits. */
export async function leave() {
  tidy();
  // A server sends by itself, once it has heard of the letter.
  const word = following() ? "said.handing" : drafts().some(sending) ? "said.leaving" : null;
  if (word) return void (await meanwhile(t(word), engine.finish()));
  // What it still does then is nothing to wait for.
  for (const window of windows()) window.hide();
  await engine.finish();
}

/** Sends what was to leave later. */
export const sendNow = (draft: Draft) => attempt(() => post(engine.unsend(draft), { was: plannedAt(draft) }));

/** The letter that is written on, if a draft is. */
const writtenOn = (draft: Draft) => begun().find(({ kept }) => kept()?.id === draft.id);

/** Goes back to a letter that is being written, wherever that is. */
function goBack(letter: Letter) {
  if (letter.place() === "window") return Window.get(letter.id)?.focus();
  const { window } = spotOf(letter.threadId);
  if (window !== "main") Window.get(window)?.focus();
  letter.editor.focus();
}

/** Turns to a conversation for something to be written to it, where that has room. Gives whether it is there. */
function turnTo(threadId: string) {
  const at = spotOf(threadId);
  if (!makeRoom(at)) return false;
  if (at === MAIN) select(threadId);
  else Window.get(at.window)?.focus();
  return true;
}

/** Goes on with a draft where it lies already, and else beside its conversation or on the desk. */
function write(draft: Draft, planned?: number | null) {
  const open = writtenOn(draft);
  const place = open?.place() ?? lies(draft);
  if (place === "window") return goBack(open!);
  if (place === "beside") {
    const threadId = (open ?? draft).threadId!;
    if (turnTo(threadId) && !open) add(again(draft, threadId, planned));
  } else if (!open) lay(again(draft, null, planned));
}

/** Opens a draft to be looked at, and one that the user writes on where they do. */
export const openDraft = (draft: Draft) => (writtenOn(draft) ? write(draft) : show(draft));

/** Lays a letter that is written there to be read: by itself, or beside the one it answers, wherever that is to lie. */
function show(draft: Draft, at = MAIN) {
  const how = { out: takenOut(draft) };
  if (lies(draft) === "desk") select(draft.id);
  else if (at === MAIN) select(draft.threadId, how);
  else openApart(draft.threadId!, how);
}

/** Remembers how things lie on the desk, for them to lie there again. */
function asItLies() {
  const [id, open, letter] = [selected(), conversation(), onDesk()];
  // What was not read by then is left at that.
  const seen = open?.thread.unread ? Infinity : undefined;
  const how = { at: open?.main.id, out: pulled(), through: goingThrough(), seen, still: true };
  return () =>
    batch(() => {
      select(id, how);
      if (!letter || letter.gone) return;
      leaving.set([]);
      const draft = drafts().find((one) => one.id === letter.kept()?.id);
      if (draft) edit(draft);
      else lay(letter);
    });
}
/** What was pressed last in the list, and how things lay before that. */
let pressed = { id: "", before: () => {} };

/**
 * Opens what is pressed in the list beside that. The second press of two has it in a window of its own instead, and what
 * was open is there again.
 */
export function openRow(row: Stop, twice = false) {
  if (!twice || touch || pressed.id !== row.id) {
    pressed = { id: row.id, before: asItLies() };
    return row.type === "draft" ? openDraft(row.draft) : select(row.id, { still: true });
  }
  const { before } = pressed;
  if (row.type === "thread") {
    before();
    return openApart(row.id);
  }
  const { draft } = row;
  if (lies(draft) === "beside") {
    before();
    openApart(draft.threadId!, { out: takenOut(draft) });
    if (!takenOut(draft)) edit(draft);
  } else if (!takenOut(draft)) {
    const letter = writtenOn(draft);
    if (letter?.place() !== "desk") before();
    if (letter?.place() === "window") goBack(letter);
    else popOut(letter ?? again(draft));
  }
}

/** Goes through the letters that wait for the user's word, as they lie in the list: an answer beside its letter. */
export function goThrough() {
  const order = new Map(rows().map(({ id }, at) => [id, at]));
  const place = ({ threadId }: Draft) => order.get(threadId ?? "") ?? Infinity;
  const [next] = [...waiting()].sort((a, b) => place(a) - place(b));
  if (!next) return;
  select(under(next), { out: true, through: true });
}

/** What is written to a letter and not there yet: first what leaves or did not get through, then what an agent wrote. */
export function written(threadId: string) {
  const mine = drafts().filter((draft) => draft.threadId === threadId && draft.kind === "reply");
  const by = (are: (draft: Draft) => unknown) => mine.filter(are);
  return [...by(sentOff), ...by(({ state }) => state === "waiting"), ...by(({ state }) => state === "declined")];
}

/** Does without what an agent wrote. */
export function decline(draft: Draft) {
  const open = selected();
  const through = goingThrough() && open === under(draft);
  const out = showing(draft.threadId).filter(({ pulled }) => pulled());
  const goOn = nextDraft();
  let was: Draft | undefined;
  const back = batch(() => {
    if (!attempt(() => (was = engine.decline(draft, "")))) return;
    const back = off({ id: draft.id, to: "gone", draft }, open);
    for (const { pulled } of out) pulled.set(false);
    if (open === draft.id) select(null);
    if (through) goThrough();
    else goOn(draft);
    // Another one takes its place as it is.
    if (selected() === open) glide(0);
    return back;
  });
  if (!back) return;
  offer(t("said.declined"), () =>
    batch(() => {
      if (!attempt(() => (was = engine.reconsider(was!)))) return;
      leaving.set([]);
      back();
      for (const { pulled } of out) pulled.set(true);
      if (open === under(draft)) show(was!);
    }),
  );
}

/** Has the agent that wrote it write it again. It hears what to change, or at least that this is not it yet. */
export function rewrite(draft: Draft, words: string) {
  const done = attempt(() => engine.decline(draft, words.trim() || t("draft.again.words")));
  if (done) toast(t("said.rewrite", { agent: assistant(draft.agent) }));
  return done;
}

/** Takes that back: what is there will do. */
export const settleFor = (draft: Draft) => attempt(() => engine.reconsider(draft));

/** Takes a draft into the user's hands, wherever it stood. */
export const edit = (draft: Draft) =>
  attempt(() => (draft.state === "queued" ? write(engine.unsend(draft), plannedAt(draft)) : write(draft)));

/** The same in a window of its own, for whoever is in another app. */
export const editApart = (draft: Draft) => popOut(again(draft, draft.threadId));

/** Lays a letter beside the one it goes with, in the place of another that may lie there. */
function add(made: Letter) {
  const at = spotOf(made.threadId);
  const there = beside(made.threadId!);
  batch(() => {
    if (makeRoom(at) && (!there || close(there))) begun.set([...begun(), made]);
  });
  if (at !== MAIN) Window.get(at.window)?.focus();
  return made;
}

/** Writes a letter beside the open one. */
const begin = (threadId: string, from: Write) => add(letter(from, threadId));

/**
 * The one answer that the strip under a letter tells of while the letter is only read. The user's own comes before what
 * an agent wrote, but not before what did not get through.
 */
export function foremost(threadId: string) {
  const [first] = written(threadId).filter((draft) => !says(draft));
  return first && sentOff(first) ? first : (unsent(threadId) ?? first);
}

/** Whether a letter that goes out tells somebody if the user comes to their meeting. That is seen where they were asked. */
const says = (draft: Draft) => draft.answer !== null && sentOff(draft) && !stuck(draft);

/** What is on its way to say whether the user comes to the meeting that a letter asks them to. */
const telling = ({ thread, main }: Open) =>
  written(thread.id).find((draft) => says(draft) && draft.messageId === main.id);

/** Whether whoever asks has heard what the user says to that. */
export function heard(open: Open) {
  const draft = telling(open);
  return !draft ? "answered" : held(draft) ? "held" : "answering";
}

/** What an assistant would say to it, if it only wrote whether the user comes. */
export function advised({ thread, main }: Open) {
  const draft = foremost(thread.id);
  if (draft?.messageId !== main.id || !draft.answer || draft.state !== "waiting") return;
  return engine.answer(main.id, draft.answer).body === draft.body ? draft : undefined;
}

/** Whether an open letter asks the user to a meeting, for them to say if they come. */
export const asked = (open: Open | null) =>
  open !== null && !open.main.outgoing && !strange(open.thread) && asks(open.main.meeting) ? open : null;

/** What a letter says that tells somebody whether the user comes to their meeting. */
export const saying = (answer: Answer, title: string, name: string) => ({
  subject: t(`meeting.subject.${answer}`, { title }),
  body: spaced(t(`meeting.letter.${answer}`, { name })),
});

/** Has whoever asks the user to a meeting told whether they come, in the place of what has not left yet. */
function tell(open: Open, answer: Answer | null) {
  const { id } = open.main;
  const before = telling(open);
  if (before?.state === "queued") engine.discard(before);
  // By now it is what they have heard, or are about to.
  const meeting = engine.thread(open.thread.id).messages.find((message) => message.id === id)?.meeting;
  if (!answer || !meeting || answer === meeting.answer) return;
  const advice = advised(open);
  if (advice?.answer === answer) return void engine.send(advice, Date.now());
  if (advice) engine.decline(advice, "");
  const write = engine.answer(id, answer);
  const said = saying(answer, meeting.title, accountOf(write.accountId)?.name || write.from);
  engine.send(engine.write(null, { ...write, ...said }), Date.now());
}

/**
 * Says whether the user comes to the meeting that the letter which is open there asks them to. The letter stays where it
 * is and shows that, and the user may say something else at any time.
 */
export function respond(at: Spot, answer: Answer) {
  const open = asked(at.open());
  if (!open) return;
  attend(at);
  if (respondTo(open, answer) && goingThrough() && at === MAIN) goThrough();
}

/** The same for a letter that need not lie open anywhere. Gives whether there was something to say. */
export function respondTo(open: Open, answer: Answer) {
  const before = open.main.meeting!.answer;
  if (before === answer || !attempt(() => tell(open, answer))) return false;
  const lasts = settings().undoSendSeconds * 1000 - 300;
  if (lasts > 0) offer(t(`meeting.said.${answer}`), () => attempt(() => tell(open, before)), { lasts });
  return true;
}

/** What an answer goes to: the open letter, or if the user wrote that, the newest that came. */
export const toAnswer = ({ messages, main }: Open) =>
  main.outgoing ? messages.findLast(({ outgoing }) => !outgoing) : main;

/**
 * Whether somebody is there to read what is written back to a letter. Nobody is at most machines: what goes to everyone or
 * brings a code asks for no answer, and other senders often say by their address that they take none.
 */
export const answerable = (open: Open) => {
  const { thread } = open;
  const letter = toAnswer(open);
  if (!letter || thread.place === "spam") return false;
  const { address } = letter.replyTo[0] ?? letter.from;
  return human(thread.kind) || (thread.kind === "notice" && !/not?[-_.]?reply/i.test(address));
};

/** The answer to a conversation that the user began and left at that. */
export const unsent = (threadId: string) =>
  drafts().find((draft) => draft.threadId === threadId && draft.kind === "reply" && draft.state === "editing");

/** Goes on with what the user began, where that lies there by itself. */
function goOn() {
  const draft = drafts().find(({ id }) => id === selected());
  if (draft?.state === "editing") edit(draft);
}

/**
 * Writes back to the letter that is open there, or to another `message` of the conversation. An answer that was begun goes
 * on, and one that an agent wrote is looked at first.
 */
export function answer(at: Spot, all: boolean, message?: Message) {
  const open = at.open();
  if (!open) return goOn();
  if (strange(open.thread)) return;
  const { thread } = open;
  const its = ({ kind, messageId }: Pick<Write, "kind" | "messageId">) =>
    kind === "reply" && (!message || messageId === message.id);
  const there = begun().find((letter) => letter.threadId === thread.id && its(words(letter)));
  const kept = drafts().find((draft) => draft.threadId === thread.id && draft.state === "editing" && its(draft));
  if (!there && !kept && !all && !message && !at.pulled() && written(thread.id)[0]?.state === "waiting")
    return takeOut(at);
  if (there?.place() === "beside" && !makeRoom(spotOf(thread.id))) return;
  const to = message ?? toAnswer(open) ?? open.main;
  const letter = there ?? (kept ? add(again(kept, thread.id)) : begin(thread.id, engine.reply(to.id, all)));
  attend(at);
  if (all) toAll(letter, to);
  if (there) goBack(there);
}

/** Puts the user's own answer to an open letter away; it stays with that. Gives whether there is room for something else. */
const aside = (at: Spot) => {
  const letter = at.open() && beside(at.open()!.thread.id, at);
  return !letter || close(letter);
};

/** Takes out what is written to an open letter already, for it to be read. */
export const takeOut = (at: Spot) =>
  batch(() => {
    if (!at.open() || !aside(at)) return;
    attend(at);
    at.pulled.set(true);
  });

/** Lets the user write an answer of their own beside the one that an agent wrote. */
export const writeOwn = (at: Spot) =>
  batch(() => {
    takeOut(at);
    answer(at, false);
  });

/** Throws away a letter that did not leave yet, also while it is being written. One that an agent wrote goes back to it. */
export function throwOut(draft: Draft) {
  if (draft.state === "waiting") return decline(draft);
  const letter = writtenOn(draft);
  letter ? discard(letter) : discardDraft(draft);
}

/** Throws away the letter that is lit in Drafts, as the button on it does. Gives whether that is what is in hand. */
export function throwLit() {
  if (!amongDrafts()) return false;
  const id = conversation()?.thread.id;
  const draft = id ? (pulled() ? written(id)[0] : foremost(id)) : drafts().find((one) => one.id === selected());
  if (draft && !sending(draft)) throwOut(draft);
  return true;
}

/** Folds the blue sheet under an open letter again. What the user wrote on it stays there. */
export const foldUp = (at: Spot) => batch(() => void (aside(at) && at.pulled.set(false)));

/** Has an answer go to everybody who got the letter: the `open` one, if it does not say which. */
function toAll(letter: Letter, open: Message) {
  const all = engine.reply(letter.messageId ?? open.id, true);
  const on = new Set(fields.flatMap((field) => letter[field]().map(({ address }) => address)));
  for (const field of ["to", "cc"] as const)
    for (const who of all[field]) if (!on.has(who.address)) enter(letter, field, who);
}

export async function forward(at: Spot, which?: Message) {
  const open = at.open();
  const message = which ?? open?.main;
  if (!message || !open) return;
  const there = () => (spotOf(open.thread.id) === MAIN ? onDesk() : null) ?? beside(open.thread.id);
  const before = there();
  try {
    if (message.held !== "whole") await meanwhile(coming(message), engine.download([message.id]));
    // What the user began meanwhile is not put away for it.
    if (there() === before) begin(open.thread.id, engine.forward(message.id));
  } catch (error) {
    complain((error as Error).message);
  }
}

/** A new letter. One that what is open asks for is written beside it. */
export function compose(start: Partial<Write> = {}, threadId: string | null = null) {
  const by = accounts().find(({ id }) => id === account()) ?? accounts()[0];
  if (!by) return;
  const from: Write = {
    accountId: by.id,
    kind: "new",
    messageId: null,
    from: by.email,
    to: [],
    cc: [],
    bcc: [],
    subject: "",
    body: "",
    files: [],
    signature: null,
    answer: null,
    remindAt: null,
    ...start,
  };
  if (threadId) begin(threadId, from);
  else lay(letter(from));
}

/** The address that somebody knows the user by. */
function knownBy(who?: Person) {
  const [accountId, from] = (who && engine.knownTo(who.address)) ?? [];
  return accountId && from ? { accountId, from } : {};
}

/** A new letter to somebody, from the address they know the user by. */
export const writeTo = (who: Person) => compose({ to: [who], ...knownBy(who) });

/** Starts the letter a `mailto:` link asks for: beside the conversation it stands `within`, or by itself if in none. */
export function composeTo(link: string, within?: Partial<Write>, threadId?: string) {
  // A plus is a plus there, not a space as on the web.
  const fields = new URLSearchParams(link.replace(/^mailto:([^?]*)\??/i, "to=$1&").replaceAll("+", "%2B"));
  const asked = (field: string) =>
    [...fields]
      .filter(([name]) => name.toLowerCase() === field)
      .map(([, value]) => value)
      .join(",");
  const people = (field: string) =>
    asked(field)
      .split(/[,;]/)
      .flatMap((one) => person(one) ?? []);
  // Plain text, line by line, as Markdown.
  const body = asked("body")
    .replace(/[\\`*_~[<]/g, "\\$&")
    .replace(/\r?\n/g, "  \n");
  const to = people("to");
  const asks = {
    ...(within ?? knownBy(to[0])),
    to,
    cc: people("cc"),
    subject: asked("subject") || within?.subject || "",
    body: body || within?.body || "",
  };
  compose(asks, threadId);
}

/** Shows a letter where the user finds it from now on. */
const showSent = (threadId: string | null) => {
  go("sent");
  if (threadId) select(threadId);
};

onHappened((event) => {
  if (event.type === "sent") {
    const name = going.get(event.draftId);
    // The letter stays in view as what it has become. Nobody turned to it, and something else may be written by now.
    if (selected() === event.draftId) select(event.threadId, { seen: Infinity });
    if (!going.delete(event.draftId) || !name) return;
    const look = { label: t("look"), run: () => showSent(event.threadId) };
    const said = spaced(t(mailbox() === "sample" ? "said.sent.sample" : "said.sent", { name }));
    onceThere(() => toast(said, look, 5000));
  }
  if (event.type === "notSent") {
    load();
    going.delete(event.draftId);
    const draft = drafts().find(({ id }) => id === event.draftId);
    if (!draft) return;
    complain(failure(draft), { label: t("look"), run: () => openDraft(draft) });
  }
});
