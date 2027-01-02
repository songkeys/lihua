import {
  computed,
  effect,
  type JSX,
  linkedSignal,
  platform,
  type PressEvent,
  signal,
  Text,
  View,
  type ViewRef,
} from "nsh";
import { t } from "nsh/i18n";
import { Haptics } from "nsh/mobile";
import { desk } from "../src/desk";
import { left } from "../src/counting";
import { copying } from "../src/files";
import { askLater, laterName, stand } from "../src/later";
import { foremost, goesTo, isUp, openRow, sending, standing } from "../src/letters";
import {
  account,
  accountOf,
  accounts,
  awaits,
  block,
  choosing,
  defers,
  filed,
  finish,
  isOn,
  isUser,
  keeps,
  known,
  moving,
  outgoing,
  page,
  type Part,
  pickAlso,
  picks,
  pickTo,
  query,
  returning,
  type Row,
  type Stop,
  strange,
  stuck,
  sweep,
  togglePin,
  toInbox,
  unfold,
  welcome,
} from "../src/mail";
import { dayOf, time } from "../src/meetings";
import { threadItems } from "../src/menus";
import { type Draft, engine, type Meeting, type Sweep, type Thread } from "../src/native";
import { attached } from "../src/placed";
import { keyOf } from "../src/shortcuts";
import { aloud, assistant, face, grouped, human, listed, moment, others, senders, to, when } from "../src/text";
import { IconButton } from "../ui/Button";
import { focus, focusWithin } from "../ui/focus";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { menuAt, menuOpen } from "../ui/Menu";
import { Swipe } from "../ui/Swipe";
import { Tip } from "../ui/Tip";
import { touch } from "../ui/touch";
import { Comes } from "./Invitation";
import { point, pointed } from "./pile";
import { among, draftSides, sides } from "./pushes";
import { Sign } from "./Sign";
import { Face } from "./Stamp";

const row = `flex-row items-center gap-3 rounded-[12px] pr-3 pl-5 transition-colors duration-120 active:bg-glass ${focusWithin}`;
/** The one that is open is the only one with a place of its own. */
const lit = (on: boolean) => (on ? "bg-glass-press" : "hover:bg-glass-hover");
/** How wide the face beside a letter is, or what stands in its place. */
export const FACE = touch ? 44 : 36;
/** How high a letter of a person is, and one that a machine sent. */
const [three, two] = touch
  ? ["min-h-[78px] py-2", "min-h-[60px] py-2"]
  : ["min-h-[70px] py-[5px]", "min-h-[52px] py-[5px]"];
/** The words of its first line. */
const name = `shrink truncate font-semibold text-foreground ${touch ? "text-base" : "text-[15px]/[20px]"}`;
/** Where the words of all rows begin, whatever stands before them. */
const INSET = touch ? "pl-[76px]" : "pl-[68px]";

/** What stands over a part of the inbox, over the letters of a day, or over what was found in one. */
export function Label(props: { text: string; sweeps?: Sweep; count?: number; at?: string }) {
  return (
    <View class="min-h-11 flex-row items-end gap-1.5 pt-4 pr-1 pl-5">
      <Text role="header" class="pb-1.5 text-small font-semibold text-muted-foreground">
        {props.text}
      </Text>
      <If when={props.count}>
        <Text class="flex-1 pb-1.5 text-small text-aside">{props.count}</Text>
      </If>
      <If when={props.at}>
        <Text class="pr-2 pb-1.5 text-xs text-aside">{props.at}</Text>
      </If>
      <If when={choosing() ? undefined : props.sweeps}>
        {(what) => (
          <View
            role="button"
            accessibilityLabel={aloud(props.text, t("part.done", { count: props.count ?? 0 }))}
            onPress={() => sweep(what())}
            hitSlop={touch ? 8 : 0}
            class={`mb-0.5 min-h-7 flex-row items-center gap-1 rounded-full px-2.5 transition-colors duration-120 hover:bg-glass-hover active:bg-glass ${focus}`}
          >
            <Icon name="check" class="size-3 tint-done" />
            <Text class="text-small text-muted-foreground">{t("part.done", { count: props.count ?? 0 })}</Text>
          </View>
        )}
      </If>
    </View>
  );
}

/** Stands for the rest of a part. */
export const More = (props: { part: Part; count: number }) => (
  <View
    role="button"
    accessibilityLabel={aloud(t(`part.${props.part}`), t("part.more", { count: props.count }))}
    onPress={() => unfold(props.part)}
    class={`${touch ? "min-h-11" : "min-h-9"} flex-row items-center gap-1 rounded-[12px] ${INSET} transition-colors duration-120 hover:bg-glass-hover active:bg-glass ${focus}`}
  >
    <Text class="text-small text-muted-foreground">{t("part.more", { count: props.count })}</Text>
    <Icon name="chevron-down" class="size-3" />
  </View>
);

/** Opens a thread, or picks it along with others: with keys as lists on the desktop do, or once one was picked by hand. */
function press(row: Stop, { modifiers, clickCount }: PressEvent) {
  if (modifiers.shift) pickTo(row.id);
  else if (modifiers.platform || modifiers.control || choosing()) pickAlso(row.id);
  else open(row, clickCount);
}

/** Opens it beside the list, or with two clicks in a window of its own. More of them do nothing else. */
const open = (row: Stop, clicks: number) => clicks < 3 && openRow(row, clicks === 2);

/** The thread whose menu was asked for last. As long as that is open, its row shows what it is about. */
const asked = signal<string | null>(null);

/** Asks what is to be done with a thread. A finger that rests on it has no other way to pick it. */
function ask(thread: Thread, { pagePosition, position }: Pick<PressEvent, "pagePosition" | "position">) {
  const items = threadItems(among(thread), { at: thread.id });
  if (!touch) return menuAt(pagePosition, items);
  void Haptics.impact();
  asked.set(thread.id);
  const pick = () => {
    choosing.set(true);
    pickAlso(thread.id);
  };
  const { left, width } = desk().list;
  menuAt(
    { x: left + width - 24, y: pagePosition.y - position.y },
    choosing() ? items : [[{ label: t("act.pick"), icon: "circle-check", onSelect: pick }], ...items],
  );
}

/** Whether a letter is among those that are picked: on the corner of the face beside it, where nothing has to make room for it. */
const Picked = (props: { on: boolean }) => (
  <View
    class={`absolute -right-1 -bottom-0.5 size-5 items-center justify-center rounded-full ${props.on ? "border-2 border-paper bg-primary" : "border-[1.5px] border-faint/70 bg-paper"}`}
  >
    <If when={props.on}>
      <Icon name="check" class="size-3 tint-primary-foreground" />
    </If>
  </View>
);

/** What can be done to a row without opening it, in the place of its time while the pointer is there. */
function Quick(props: { thread: Thread }) {
  const thread = () => props.thread;
  return (
    <View class="absolute top-0.5 right-1.5 hidden flex-row gap-0.5 group-hover:flex">
      <If
        when={!strange(thread())}
        else={
          <>
            <IconButton
              small
              icon="ban"
              label={t("screener.block")}
              shortcut={keyOf("block")}
              onPress={() => block([thread()])}
            />
            <IconButton
              small
              icon="user-round-check"
              label={t("screener.welcome")}
              shortcut={keyOf("welcome")}
              onPress={() => welcome([thread()])}
            />
          </>
        }
      >
        <If when={keeps(thread())}>
          <IconButton
            small
            icon={thread().pinned ? "pinned" : "pin"}
            iconClass={thread().pinned ? "tint-pin" : undefined}
            label={t(thread().pinned ? "act.unpin" : "act.pin")}
            shortcut={keyOf("pin")}
            onPress={() => togglePin([thread()])}
          />
        </If>
        <If when={defers([thread()])}>
          <IconButton
            small
            icon="alarm-clock"
            label={t(laterName([thread()]))}
            shortcut={keyOf("later")}
            onPress={() => askLater([thread()], thread().id)}
          />
        </If>
        <If
          when={!filed(thread())}
          else={<IconButton small icon="inbox" label={t("act.inbox")} onPress={() => toInbox([thread()])} />}
        >
          <IconButton
            small
            icon="check"
            label={t("act.done")}
            shortcut={keyOf("done")}
            onPress={() => finish([thread()])}
          />
        </If>
      </If>
    </View>
  );
}

/**
 * What there is for the user to go on with: an answer they began, one that waits for their word, or a letter of theirs
 * that is back since nobody has answered it.
 */
const answer = (thread: Thread): "draft" | "answered.short" | "unanswered" | null => {
  const state = foremost(thread.id)?.state;
  if (state === "editing") return "draft";
  if (state === "waiting") return "answered.short";
  return thread.wokenAt && awaits(thread) ? "unanswered" : null;
};

const nameIn = (thread: Thread) => {
  if (!human(thread.kind)) return face(thread);
  return outgoing() ? others(thread) : senders(thread);
};

/** The meeting that a letter asks the user to, which a line about it tells of. Of their own they hear who comes. */
const meets = ({ kind, meeting }: Thread) =>
  kind === "invitation" && meeting && !isUser(meeting.organizer.address) ? meeting : null;

/** What the user said to it. Once it is called off that makes no difference. */
const goes = (thread: Thread) => (meets(thread)?.method === "request" ? meets(thread)!.answer : null);

/** What a guest says to a meeting of the user's. */
const guestSays = ({ kind, meeting }: Thread) =>
  kind === "notice" && meeting?.method === "reply" && meeting.answer ? t(`meeting.comes.${meeting.answer}`) : null;

/** A letter as it is read out: who and what about first, then what else one sees of it. */
export const read = (thread: Thread, at = moment(thread.date)) =>
  aloud(
    thread.unread && !outgoing() && t("unread"),
    nameIn(thread),
    thread.subject,
    at,
    thread.count > 1 && t("activity.letter", { count: thread.count }),
    answer(thread) && t(answer(thread)!),
    thread.code && t("code.of", { code: grouped(thread.code) }),
    thread.hasAttachments && t("search.files"),
    meets(thread)?.method === "cancel" && t("meeting.off"),
    meets(thread) && time(meets(thread)!),
    goes(thread) && t(`meeting.said.${goes(thread)!}`),
    guestSays(thread),
    thread.pinned && t("pinned"),
    thread.muted && t("muted"),
    accounts().length > 1 && !account() && accountOf(thread.accountId)?.label,
    thread.note?.text,
  );

/** The same for one that goes out. */
const readDraft = (draft: Draft) =>
  aloud(standing(draft).text, goesTo(draft) ? to(goesTo(draft)) : t("draft.nobody"), draft.subject);

/** Something in a few words, on a scrap of paper of its own. */
const Chip = (props: { icon: IconName; red?: boolean; children: string }) => (
  <View
    class={`min-h-[19px] shrink-0 flex-row items-center gap-1 rounded-[5px] px-1.5 ring-1 ${props.red ? "bg-destructive-soft ring-destructive/25" : "bg-blue ring-blue-line"}`}
  >
    <Icon name={props.icon} class={`size-3 ${props.red ? "tint-destructive" : "tint-blue-ink"}`} />
    <Text class={`text-[11px]/[15px] font-medium ${props.red ? "text-destructive" : "text-blue-ink"}`}>
      {props.children}
    </Text>
  </View>
);

/**
 * A letter in three lines: who wrote, what it is about, and how it begins. The first is heavy, the second dark and the
 * third pale, so that each can be gone through by itself. Of what machines send there are only the first two.
 */
export function ThreadRow(props: { thread: Thread; at: string }) {
  const thread = () => props.thread;
  const person = () => human(thread().kind);
  /** Whether buttons come up where the pointer is, in the place of the time. */
  const quick = () => platform.desktop && !picks().length;
  /** What is taken back is there at once, but its words only once the rows that were there have made room for them. */
  const back = computed(() => returning()?.ids.includes(thread().id) ?? false);
  const comes = linkedSignal(back);
  effect(() => void (comes() && setTimeout(() => comes.set(false), 90)));
  let place!: ViewRef;
  effect(() => stand(thread().id, place));
  const stop = () => ({ type: "thread", id: thread().id, thread: thread(), at: props.at }) as const;
  const on = () => isOn(stop());
  return (
    <Swipe id={known(thread())} sides={sides(thread())}>
      <View
        ref={place}
        role="button"
        accessibilityLabel={read(thread(), props.at)}
        accessibilityState={{ selected: on() }}
        onPress={(e) => press(stop(), e)}
        onMouseMove={(e) => point(thread().id, e)}
        onMouseLeave={() => pointed.set(null)}
        onContextMenu={(e) => ask(thread(), e)}
        onLongPress={touch ? (e) => ask(thread(), e) : undefined}
        class={`${quick() ? "group" : ""} ${person() ? three : two} ${row} ${lit(on() || (menuOpen() && asked() === thread().id))}`}
      >
        <If when={thread().unread && !outgoing() && !choosing()}>
          <View
            class={`absolute top-1/2 rounded-full bg-primary ${touch ? "left-[5px] -mt-[5px] size-2.5" : "left-1.5 -mt-1 size-2"}`}
          />
        </If>
        <View>
          <Sign thread={thread()} size={FACE} />
          <If when={choosing()}>
            <Picked on={on()} />
          </If>
        </View>
        <View
          class={`min-w-0 flex-1 ${comes() || moving().includes(thread().id) ? "opacity-0" : "transition-opacity duration-180"}`}
        >
          <View class="flex-row items-center gap-1.5">
            <Text class={name}>{nameIn(thread())}</Text>
            <If when={thread().count > 1}>
              <Text class="text-xs text-aside">{thread().count}</Text>
            </If>
            <If when={thread().hasAttachments}>
              <Icon name="paperclip" class="size-3 tint-aside" />
            </If>
            <If when={thread().pinned && !(page() === "pinned" && query() === null)}>
              <Icon name="pinned" class="size-3 tint-pin" />
            </If>
            <If when={thread().muted}>
              <Icon name="bell-off" class="size-3 tint-aside" />
            </If>
            <View class="flex-1" />
            <View class="flex-row items-center gap-1.5 group-hover:min-w-20 group-hover:opacity-0">
              {/* Where it was found, if that is not the inbox, and which of the user's own letters are to come back. */}
              <If when={query() !== null || (outgoing() && thread().place === "later") ? lies(thread()) : undefined}>
                {(icon) => <Icon name={icon()} class="size-3 tint-aside" />}
              </If>
              <Text class="text-xs text-aside">{props.at}</Text>
            </View>
          </View>
          <About thread={thread()} />
        </View>
        <If when={quick()}>
          <Quick thread={thread()} />
        </If>
      </View>
    </Swipe>
  );
}

const chips = { draft: "file-pen", "answered.short": "bot", unanswered: "alarm-clock" } as const;
const icons = { done: "circle-check", later: "alarm-clock", spam: "octagon-alert", trash: "trash-2" } as const;
const lies = ({ place }: Thread): IconName | undefined => icons[place as keyof typeof icons];

/**
 * What a letter is called, and under it where in it something was found, what somebody noted down about it, in the blue
 * ink of this side, when a meeting is, or how it begins.
 */
function About(props: { thread: Thread }) {
  const thread = () => props.thread;
  const person = () => human(thread().kind);
  const found = () => (thread().found?.text.length ? thread().found!.text : null);
  const note = () => (outgoing() || found() ? null : thread().note);
  const chip = () => (outgoing() ? null : answer(thread()));
  const meeting = () => (found() || note() ? null : meets(thread()));
  /** The last words are the user's own, where the name over them is that of somebody else. */
  const mine = () => !outgoing() && awaits(thread()) && !thread().recipients.length;
  const words = () => (mine() && thread().snippet ? t("mine", { words: thread().snippet }) : thread().snippet);
  const says = () => note()?.text ?? guestSays(thread()) ?? (person() ? words() : "");
  const end = () => (
    <>
      <If when={chip()}>{(chip) => <Chip icon={chips[chip()]}>{t(chip())}</Chip>}</If>
      <If when={chip() ? null : goes(thread())}>{(answer) => <Comes answer={answer()} class="mr-px" />}</If>
    </>
  );
  const third = () => !!(found() || meeting() || says());
  return (
    <>
      <View class="min-h-5 flex-row items-center gap-2">
        <If when={thread().code}>
          <Code thread={thread()} />
        </If>
        <Text class="min-w-0 flex-1 truncate text-sm text-foreground">
          <Marked
            of={thread().found?.subject.length ? thread().found!.subject : [thread().subject || t("draft.untitled")]}
          />
        </Text>
        <If when={!third()}>{end()}</If>
      </View>
      <If when={third()}>
        <View class="min-h-5 flex-row items-center gap-2">
          <Text
            class={`min-w-0 flex-1 truncate text-small ${note() ? "text-blue-ink" : "text-aside"}`}
            tooltip={note() ? <Tip label={noted(thread())} /> : undefined}
          >
            <If
              when={found()}
              else={
                <If when={meeting()} else={says()}>
                  {(meeting) => <When meeting={meeting()} />}
                </If>
              }
            >
              {(found) => <Marked of={found()} />}
            </If>
          </Text>
          {end()}
        </View>
      </If>
    </>
  );
}

/** When a meeting is, or that it is not any more. */
const When = (props: { meeting: Meeting }): JSX.Element => (
  <If when={props.meeting.method === "cancel"} else={time(props.meeting, true)}>
    {`${t("meeting.off")}  `}
    <Text class="line-through">{dayOf(props.meeting)}</Text>
  </If>
);

/** Who noted something down about a letter, and when. */
const noted = ({ note }: Thread) =>
  note ? aloud(note.agent ? assistant(note.agent) : t("me"), moment(note.at, true)) : "";

/** Words of which every second piece is what was looked for. */
export function Marked(props: { of: string[] }): JSX.Element {
  return (
    <Each of={props.of}>
      {(piece, at) => <Text class={at() % 2 ? "font-semibold text-primary" : ""}>{piece()}</Text>}
    </Each>
  );
}

/** A sign-in code, ready to copy: in the list, or as what a letter is there for. While one picks, a press is for its row. */
export function Code(props: { thread: Thread; main?: boolean }) {
  const code = () => grouped(props.thread.code!);
  const { copied, copy } = copying(() => props.thread.code!);
  const Says = (it: { words: string; done?: boolean; class?: string }) => (
    <View class={`flex-row items-center justify-center ${props.main ? "gap-2" : "gap-1.5"} ${it.class ?? ""}`}>
      <Icon
        name={it.done ? "check" : "copy"}
        class={props.main ? "size-4 tint-primary-foreground" : `size-3 ${it.done ? "tint-done" : ""}`}
      />
      <Text
        class={`font-semibold ${props.main ? "text-base text-primary-foreground" : `text-small ${it.done ? "text-done" : "text-foreground"}`}`}
        style={{ fontVariant: ["tabular-nums"], letterSpacing: 0.6 }}
      >
        {it.words}
      </Text>
    </View>
  );
  return (
    <View
      role="button"
      accessibilityLabel={t("code.copy", { code: code(), name: face(props.thread) })}
      onPress={copy}
      hitSlop={touch ? 8 : 0}
      class={`shrink-0 justify-center rounded-full transition-[background-color,transform] duration-120 active:scale-[0.97] ${focus} ${choosing() ? "pointer-events-none" : ""} ${props.main ? "min-h-10 self-start bg-primary px-5 hover:bg-primary/90 active:bg-primary/80" : `min-h-6 bg-glass px-2.5 ring-1 hover:bg-glass-press ${copied() ? "ring-done/50" : "ring-border"}`}`}
    >
      <If when={props.main} else={<Says words={code()} done={copied()} />}>
        <Says words={t("code.take", { code: code() })} class={copied() ? "opacity-0" : ""} />
        {/* In the place of the others, so that the button stays as wide as it was. */}
        <If when={copied()}>
          <Says words={t("said.copied.quietly")} done class="absolute inset-0" />
        </If>
      </If>
    </View>
  );
}

/** The words of a letter that goes out, in one line. */
export const begins = (draft: Draft) =>
  engine.opening(draft) || listed(draft.files.map(({ name }) => name)) || t("draft.empty");

export function DraftRow(props: { row: Extract<Row, { type: "draft" }> }) {
  const draft = () => props.row.draft;
  const names = () => goesTo(draft()) || t("draft.nobody");
  /** One that came back lies among what came, so it says whose it is. */
  const back = () => stuck(draft());
  /** What an assistant wrote, and who it is that sends one. */
  const theirs = () => {
    const { state, agent } = draft();
    if (state === "waiting") return t("answered.short");
    return state === "queued" && agent ? assistant(agent) : null;
  };
  const on = () => isUp(props.row);
  let place!: ViewRef;
  effect(() => stand(draft().id, place));
  const at = () => {
    if (sending(draft())) return t("draft.sending");
    if (draft().state === "declined") return t("draft.rewriting");
    return left(draft()) ?? when(draft().sendAt ?? draft().updatedAt);
  };
  return (
    <Swipe id={draft().id} sides={draftSides(draft())}>
      <View
        ref={place}
        role="button"
        accessibilityLabel={readDraft(draft())}
        accessibilityState={{ selected: on() }}
        onPress={(e) => open(props.row, e.clickCount)}
        class={`${three} ${row} ${lit(on())}`}
      >
        <Face of={draft().to[0]?.address || names()} name={goesTo(draft())} size={FACE} />
        <View class="min-w-0 flex-1">
          <View class="flex-row items-center gap-1.5">
            <Text class={name}>{page() === "drafts" ? names() : to(names())}</Text>
            <If when={attached(draft()).length}>
              <Icon name="paperclip" class="size-3 tint-aside" />
            </If>
            <View class="flex-1" />
            <If when={draft().state === "queued" && !sending(draft())}>
              <Icon name="clock" class="size-3 tint-aside" />
            </If>
            <Text class="text-xs text-aside">{at()}</Text>
          </View>
          <Text class="truncate text-sm text-foreground">{draft().subject || t("draft.untitled")}</Text>
          <View class="min-h-5 flex-row items-center gap-2">
            <Text class="min-w-0 flex-1 truncate text-small text-aside">
              {draft().error ? t("draft.offline") : begins(draft())}
            </Text>
            <If when={back()} else={<If when={theirs()}>{(words) => <Chip icon="bot">{words()}</Chip>}</If>}>
              <Chip red icon="circle-alert">
                {t(draft().state === "unsure" ? "draft.unsure.short" : "draft.failed")}
              </Chip>
            </If>
          </View>
        </View>
      </View>
    </Swipe>
  );
}
