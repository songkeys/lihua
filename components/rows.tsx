import { computed, effect, fontScale, type JSX, linkedSignal, type PressEvent, Text, View, type ViewRef } from "nsh";
import { Menu } from "nsh/desktop";
import { t } from "nsh/i18n";
import { copyCode } from "../src/files";
import { askLater, stand } from "../src/later";
import { foremost, goesTo, openDraft, sending, standing, throwOut } from "../src/letters";
import {
  account,
  accountOf,
  accounts,
  block,
  codes,
  filed,
  finish,
  home,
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
  select,
  strange,
  stuck,
  sweep,
  togglePin,
  toggleRead,
  toInbox,
  trash,
  unfold,
  welcome,
} from "../src/mail";
import { dayOf, time } from "../src/meetings";
import { threadItems } from "../src/menus";
import { type Draft, engine, type Meeting, type Sweep, type Thread } from "../src/native";
import { keyOf } from "../src/shortcuts";
import { aloud, assistant, face, grouped, human, moment, others, senders, to, when } from "../src/text";
import { IconButton } from "../ui/Button";
import { focus, focusWithin } from "../ui/focus";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { oneLine } from "../ui/line";
import { type Act, type Sides, Swipe } from "../ui/Swipe";
import { Tip } from "../ui/Tip";
import { Comes } from "./Invitation";
import { point, pointed } from "./pile";
import { Sign } from "./Sign";
import { Stamp } from "./Stamp";

const row = `group flex-row items-center gap-3.5 rounded-[12px] pr-3 pl-2.5 transition-colors duration-120 active:bg-glass ${focusWithin}`;
/** The one that is open is the only one with a place of its own. */
const lit = (on: boolean) => (on ? "bg-glass-press" : "hover:bg-glass-hover");
/** Where the words of all rows begin, whatever stands before them. */
const INSET = "pl-[52px]";

/** What stands over a part of the inbox, or over the letters of a day. */
export function Label(props: { text: string; sweeps?: Sweep; count?: number }) {
  return (
    <View class="min-h-9 flex-row items-end gap-1.5 pt-3 pr-1 pl-2.5">
      <Text role="header" class="pb-1.5 text-[13px]/[18px] font-semibold text-muted-foreground">
        {props.text}
      </Text>
      <If when={props.count}>
        <Text class="flex-1 pb-1.5 text-[13px]/[18px] text-faint">{props.count}</Text>
      </If>
      <If when={props.sweeps}>
        {(what) => (
          <View
            role="button"
            accessibilityLabel={aloud(props.text, t("part.done", { count: props.count ?? 0 }))}
            onPress={() => sweep(what())}
            class={`mb-0.5 h-7 flex-row items-center gap-1 rounded-full px-2.5 transition-colors duration-120 hover:bg-glass-hover active:bg-glass ${focus}`}
          >
            <Icon name="check" class="size-3 tint-done" />
            <Text class="text-[13px]/[18px] text-muted-foreground">{t("part.done", { count: props.count ?? 0 })}</Text>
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
    class={`h-9 flex-row items-center gap-1 rounded-[12px] ${INSET} transition-colors duration-120 hover:bg-glass-hover active:bg-glass ${focus}`}
  >
    <Text class="text-[13px]/[18px] text-muted-foreground">{t("part.more", { count: props.count })}</Text>
    <Icon name="chevron-down" class="size-3" />
  </View>
);

/** Opens a thread, or picks it along with others the way lists on the desktop do. */
function press(id: string, { modifiers }: PressEvent) {
  if (modifiers.shift) pickTo(id);
  else if (modifiers.platform || modifiers.control) pickAlso(id);
  else select(id);
}

/** What a menu over a row is about: all that were picked, if it is one of them. */
const among = (thread: Thread) => (picks().some((one) => one.id === thread.id) ? picks() : [thread]);

const deletes = (run: () => void): Act => ({
  icon: "trash-2",
  name: t("act.trash"),
  tone: "destructive",
  leaves: true,
  run,
});

/** What two fingers do to a row. What is done more often takes the shorter way. */
const sides = (thread: Thread): Sides => {
  const them = among(thread);
  const trashed = deletes(() => trash(them));
  if (strange(thread)) {
    // Whoever was let in long ago stays that, if they were picked along.
    const waiting = them.filter(strange);
    return {
      right: {
        near: {
          icon: "user-round-check",
          name: t("screener.welcome"),
          tone: "primary",
          leaves: true,
          run: () => welcome(waiting),
        },
      },
      left: {
        far: { icon: "ban", name: t("screener.block"), tone: "destructive", leaves: true, run: () => block(waiting) },
      },
    };
  }
  const pinned = them.every((one) => one.pinned);
  const pin: Act = {
    icon: "pin",
    name: t(pinned ? "act.unpin" : "act.pin"),
    tone: "pin",
    leaves: home() || (page() === "pinned" && pinned),
    run: () => togglePin(them),
  };
  if (filed(thread))
    return {
      right: {
        near: { icon: "inbox", name: t("page.inbox"), tone: "primary", leaves: true, run: () => toInbox(them) },
      },
      left: { near: keeps(thread) ? pin : undefined, far: thread.place === "trash" ? undefined : trashed },
    };
  const unread = them.some((one) => one.unread);
  return {
    right: {
      near: { icon: "check", name: t("act.done"), tone: "done", leaves: true, run: () => finish(them) },
      far: {
        icon: unread ? "mail-open" : "mail",
        name: t(unread ? "read" : "unread"),
        tone: "primary",
        run: () => toggleRead(them),
      },
    },
    left: { near: pin, far: trashed },
  };
};

/** The same for a letter that did not leave yet. By the time it is thrown out its row may be used for another. */
const draftSides = (draft: Draft): Sides => ({
  right: {},
  left: sending(draft) ? {} : { far: deletes(() => throwOut(draft)) },
});

/** What can be done to a row without opening it, over its end while the pointer is there. */
function Quick(props: { thread: Thread }) {
  const thread = () => props.thread;
  return (
    <View class="absolute top-1/2 right-2 -mt-[17px] hidden flex-row gap-0.5 rounded-full bg-popover-solid p-0.5 shadow-md ring-1 ring-border group-hover:flex">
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
            icon="pin"
            iconClass={thread().pinned ? "tint-pin" : undefined}
            label={t(thread().pinned ? "act.unpin" : "act.pin")}
            shortcut={keyOf("pin")}
            onPress={() => togglePin([thread()])}
          />
        </If>
        <If
          when={!filed(thread())}
          else={<IconButton small icon="inbox" label={t("act.inbox")} onPress={() => toInbox([thread()])} />}
        >
          <IconButton
            small
            icon="alarm-clock"
            label={t("act.later")}
            shortcut={keyOf("later")}
            onPress={() => askLater([thread()], thread().id)}
          />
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

/** What lies under a letter for the user to go on with: an answer they began, or one that waits for their word. */
const answer = ({ id }: Thread): "draft" | "answered.short" | null => {
  const state = foremost(id)?.state;
  return state === "editing" ? "draft" : state === "waiting" ? "answered.short" : null;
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
    class={`h-[19px] shrink-0 flex-row items-center gap-1 rounded-[5px] px-1.5 ring-1 ${props.red ? "bg-destructive-soft ring-destructive/25" : "bg-blue ring-blue-line"}`}
  >
    <Icon name={props.icon} class={`size-3 ${props.red ? "tint-destructive" : "tint-blue-ink"}`} />
    <Text class={`text-[11px]/[15px] font-medium ${props.red ? "text-destructive" : "text-blue-ink"}`}>
      {props.children}
    </Text>
  </View>
);

/** A letter in two lines: who wrote, and what it is about. What machines send is set smaller, and says no more. */
export function ThreadRow(props: { thread: Thread; at: string }) {
  const thread = () => props.thread;
  const person = () => human(thread().kind);
  const fresh = () => thread().unread && !outgoing();
  const name = () => `${person() ? "text-base" : "text-sm"} text-foreground ${oneLine}`;
  /** The code somebody is probably waiting for now is ready to be copied here. */
  const code = () => (codes().some(({ id }) => id === thread().id) ? thread().code : null);
  /** What is taken back is there at once, but its words only once the rows that were there have made room for them. */
  const back = computed(() => returning()?.ids.includes(thread().id) ?? false);
  const comes = linkedSignal(back);
  effect(() => void (comes() && setTimeout(() => comes.set(false), 90)));
  let place!: ViewRef;
  effect(() => stand(thread().id, place));
  const on = () => isOn({ type: "thread", id: thread().id, thread: thread(), at: props.at });
  return (
    <Swipe id={known(thread())} sides={sides(thread())}>
      <View
        ref={place}
        role="button"
        accessibilityLabel={read(thread(), props.at)}
        accessibilityState={{ selected: on() }}
        onPress={(e) => press(thread().id, e)}
        onMouseMove={(e) => point(thread().id, e)}
        onMouseLeave={() => pointed.set(null)}
        onContextMenu={() => void Menu.popup(threadItems(among(thread())))}
        class={`${person() ? "min-h-[58px]" : "min-h-[50px]"} py-1.5 ${row} ${lit(on())}`}
      >
        <Sign thread={thread()} />
        {/* It hangs in the gap, so that all names begin at one edge. */}
        <If when={fresh()}>
          <View class="absolute top-1/2 left-[42px] -mt-[3px] size-1.5 rounded-full bg-primary" />
        </If>
        <View
          class={`min-w-0 flex-1 ${comes() || moving().includes(thread().id) ? "opacity-0" : "transition-opacity duration-180"}`}
        >
          <View class="flex-row items-center gap-1.5">
            <View class="min-w-0 shrink">
              <Text class={`${name()} ${fresh() ? "font-semibold" : ""}`}>{nameIn(thread())}</Text>
              {/* What is beside it stays where it is when it was read. */}
              <View class="h-0 overflow-hidden" accessibilityElementsHidden>
                <Text class={`${name()} font-semibold`}>{nameIn(thread())}</Text>
              </View>
            </View>
            <If when={thread().count > 1}>
              <Text class="text-xs text-muted-foreground">{thread().count}</Text>
            </If>
            <If when={thread().hasAttachments}>
              <Icon name="paperclip" class="size-3" />
            </If>
            <If when={thread().pinned && !(page() === "pinned" && query() === null)}>
              <Icon name="pin" class="size-3 tint-pin" />
            </If>
            <If when={thread().muted}>
              <Icon name="bell-off" class="size-3" />
            </If>
            <View class="flex-1" />
            <If when={!code()}>
              {/* Where it was found, if that is not the inbox. */}
              <If when={query() !== null ? lies(thread()) : undefined}>
                {(icon) => <Icon name={icon()} class="size-3" />}
              </If>
              <Text class="text-xs text-muted-foreground transition-opacity duration-120 group-hover:opacity-0">
                {props.at}
              </Text>
            </If>
          </View>
          <About thread={thread()} fresh={fresh()} />
        </View>
        <If when={code()} else={<If when={!picks().length}>{() => <Quick thread={thread()} />}</If>}>
          <Code thread={thread()} />
        </If>
      </View>
    </Swipe>
  );
}

const icons = { done: "circle-check", later: "alarm-clock", spam: "octagon-alert", trash: "trash-2" } as const;
const lies = ({ place }: Thread): IconName | undefined => icons[place as keyof typeof icons];

/** What a letter is called, and then what somebody noted down about it, in the blue ink of this side, or how it begins. */
function About(props: { thread: Thread; fresh: boolean }) {
  const thread = () => props.thread;
  const person = () => human(thread().kind);
  const found = () => (thread().found?.text.length ? thread().found!.text : null);
  const note = () => (outgoing() || thread().found ? null : thread().note);
  const chip = () => (outgoing() ? null : answer(thread()));
  const meeting = () => (note() ? null : meets(thread()));
  const small = () => (person() ? "text-sm" : "text-[13px]/[18px]");
  return (
    <>
      {/* The words make room for the buttons, and are not seen to go on under them. */}
      <View class="flex-row items-center gap-2.5 group-hover:pr-24">
        {/*
          What does not find at least a few words' room beside the subject falls out of sight below it. When a meeting
          is stays there, and what it is called makes room.
        */}
        <View
          class={`-mr-2.5 min-w-0 flex-1 flex-row overflow-hidden ${meeting() ? "" : "flex-wrap"}`}
          style={{ height: (person() ? 20 : 18) * fontScale() }}
        >
          <Text
            class={`max-w-full truncate pr-2.5 ${meeting() ? "min-w-12 shrink-[1000]" : ""} ${small()} ${props.fresh && person() ? "text-foreground" : "text-muted-foreground"}`}
          >
            <Marked
              of={thread().found?.subject.length ? thread().found!.subject : [thread().subject || t("draft.untitled")]}
            />
          </Text>
          {/* Once it finds room it is there, and does not come from down there across the subject. */}
          <Each of={found() || !(person() || guestSays(thread())) ? [] : [chip()]}>
            {() => (
              <Text
                class={`truncate pr-2.5 ${small()} ${meeting() ? "min-w-0 shrink" : "min-w-[82px] flex-1 basis-[82px]"} ${note() ? "text-blue-ink" : "text-faint"}`}
                tooltip={note() ? <Tip label={noted(thread())} /> : undefined}
              >
                <If when={meeting()} else={note()?.text ?? guestSays(thread()) ?? thread().snippet}>
                  {(meeting) => <When meeting={meeting()} />}
                </If>
              </Text>
            )}
          </Each>
        </View>
        <If when={chip()}>
          {(chip) => (
            <View class="group-hover:hidden">
              <Chip icon={chip() === "draft" ? "file-pen" : "bot"}>{t(chip())}</Chip>
            </View>
          )}
        </If>
        <If when={chip() ? null : goes(thread())}>
          {(answer) => <Comes answer={answer()} class="mr-px group-hover:hidden" />}
        </If>
      </View>
      {/* Where in the letter it was found. */}
      <If when={found()}>
        {(found) => (
          <Text class={`text-[13px]/[18px] text-faint ${oneLine}`}>
            <Marked of={found()} />
          </Text>
        )}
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

/** A sign-in code, ready to copy: in the list, or as what a letter is there for. */
export function Code(props: { thread: Thread; main?: boolean }) {
  const code = () => grouped(props.thread.code!);
  return (
    <View
      role="button"
      accessibilityLabel={t("code.copy", { code: code(), name: face(props.thread) })}
      onPress={() => copyCode(props.thread.code!)}
      class={`shrink-0 flex-row items-center gap-2 rounded-full transition-[background-color,transform] duration-120 active:scale-[0.97] ${focus} ${props.main ? "h-10 self-start bg-primary px-5 hover:bg-primary/90 active:bg-primary/80" : "-mr-1.5 h-8 bg-glass pr-3 pl-3.5 ring-1 ring-border hover:bg-glass-press"}`}
    >
      <If when={props.main}>
        <Icon name="copy" class="size-4 tint-primary-foreground" />
      </If>
      <Text
        class={`text-base font-semibold ${props.main ? "text-primary-foreground" : "text-foreground"}`}
        style={{ fontVariant: ["tabular-nums"], letterSpacing: 0.6 }}
      >
        {props.main ? t("code.take", { code: code() }) : code()}
      </Text>
      <If when={!props.main}>
        <Icon name="copy" class="size-3.5" />
      </If>
    </View>
  );
}

/** The words of a letter that goes out, in one line. */
export const begins = (draft: Draft) => engine.opening(draft) || t("draft.empty");

export function DraftRow(props: { row: Extract<Row, { type: "draft" }> }) {
  const draft = () => props.row.draft;
  const names = () => goesTo(draft()) || t("draft.nobody");
  /** One that came back lies among what came, so it says whose it is. */
  const back = () => stuck(draft());
  const waits = () => draft().state === "waiting";
  const on = () => isOn(props.row);
  const at = () => {
    if (sending(draft())) return t("draft.sending");
    return draft().state === "declined" ? t("draft.rewriting") : when(draft().sendAt ?? draft().updatedAt);
  };
  return (
    <Swipe id={draft().id} sides={draftSides(draft())}>
      <View
        role="button"
        accessibilityLabel={readDraft(draft())}
        accessibilityState={{ selected: on() }}
        onPress={() => openDraft(draft())}
        class={`min-h-[58px] py-1.5 ${row} ${lit(on())}`}
      >
        <Stamp of={draft().to[0]?.address || names()} name={goesTo(draft())} class="w-7" />
        <View class="min-w-0 flex-1">
          <View class="flex-row items-center gap-1.5">
            <Text class={`shrink text-base text-foreground ${oneLine} ${back() ? "font-semibold" : ""}`}>
              {page() === "drafts" ? names() : to(names())}
            </Text>
            <View class="flex-1" />
            <If when={draft().state === "queued" && !sending(draft())}>
              <Icon name="clock" class="size-3" />
            </If>
            <Text class="text-xs text-muted-foreground">{at()}</Text>
          </View>
          <View class="flex-row items-center gap-2.5">
            <Text class={`min-w-0 flex-1 text-sm text-muted-foreground ${oneLine}`}>
              {draft().subject || t("draft.untitled")}
              <Text class="text-faint">
                {back() ? "" : `　${draft().error ? t("draft.offline") : begins(draft())}`}
              </Text>
            </Text>
            <If
              when={back()}
              else={
                <If when={waits()}>
                  <Chip icon="bot">{t("answered.short")}</Chip>
                </If>
              }
            >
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
