import { batch, computed, fontScale, localeSettings, Scroll, signal, Text, untracked, View, type ViewRef } from "nsh";
import { t } from "nsh/i18n";
import { desk, RAIL, TOP } from "../src/desk";
import { openDraft, show } from "../src/letters";
import { activity, agents, drafts, go, reveal, revert, tellMore, tidying, toldAll } from "../src/mail";
import { type Activity, engine, type Verb } from "../src/native";
import { aloud, assistant, clock, day, senders, spaced } from "../src/text";
import { openSettings } from "../src/windows";
import { Button } from "../ui/Button";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import { oneLine } from "../ui/line";
import { laid } from "./motion";
import { Sheet } from "./Paper";
import { Sign } from "./Sign";
import { Mark, Stamp } from "./Stamp";

/** What an assistant did in one go, whether it took one command or one for each letter. */
type Batch = { id: string; items: Activity[] };
/** What one assistant did on one day. */
type Stint = { id: string; agent: string | null; at: number; batches: Batch[] };

const TEN_MINUTES = 600_000;

/** Whether an assistant did this right before the other: the same thing, for the same reason. What it wrote is told letter by letter. */
const goesWith = (item: Activity, next: Activity) =>
  item.batch === next.batch ||
  (item.agent === next.agent &&
    item.verb === next.verb &&
    item.reason === next.reason &&
    !item.draftId &&
    next.at - item.at < TEN_MINUTES);

function batches(items: Activity[]): Batch[] {
  const out: Batch[] = [];
  const written = new Set<string>();
  for (const item of items) {
    // Only the last thing that happened to a letter it wrote is news: first it is a draft, then it waits for a word.
    if (item.draftId && written.has(item.draftId)) continue;
    if (item.draftId) written.add(item.draftId);
    const last = out.at(-1);
    if (last && goesWith(item, last.items.at(-1)!)) last.items.push(item);
    else out.push({ id: item.batch, items: [item] });
  }
  return out;
}

/** By day, and on each day by assistant. */
function stints(all: Batch[]): Stint[] {
  const out: Stint[] = [];
  for (const batch of all) {
    const { agent, at } = batch.items[0];
    const id = `${agent} ${new Date(at).toDateString()}`;
    const same = out.find((stint) => stint.id === id);
    if (same) same.batches.push(batch);
    else out.push({ id, agent, at, batches: [batch] });
  }
  return out;
}

/** How much is shown before one asks for more: of all that was done, and of the letters in one go. */
const RECENT = 20;
const FEW = 5;

/** What stands beside the words: who did it, and when. The time takes more room with AM and PM. */
const margin = () => Math.max(1, fontScale()) * (localeSettings().hourCycle.startsWith("h1") ? 64 : 48);

/** What assistants did, newest first, each with a way back: a note they left on the desk. */
export function Log() {
  const most = signal(RECENT);
  const all = computed(() => batches(activity()));
  const shown = computed(() => stints(all().slice(0, most())));
  const room = () => desk().width - RAIL;
  const width = () => Math.min(680 * Math.max(1, fontScale()), room() - 40);
  const comes = laid(untracked(desk).room.height);
  const earlier = () => {
    most.update((now) => now + RECENT);
    if (all().length < most() && !toldAll()) tellMore();
  };
  return (
    <Sheet
      class="absolute overflow-hidden"
      style={{
        top: TOP,
        left: RAIL + (room() - width()) / 2,
        width: width(),
        maxHeight: desk().room.height,
        ...comes,
      }}
    >
      <Scroll class="min-h-0 shrink" contentClass="px-11 pt-9 pb-10" fadingEdgeLength={{ start: 32, end: 32 }}>
        <Text role="header" class="text-2xl font-semibold tracking-[-0.01em] text-foreground">
          {t(all().length ? "page.activity" : "empty.activity")}
        </Text>
        <If when={all().length} else={<Nothing />}>
          <Each of={shown()} key={(stint) => stint.id}>
            {(stint) => <StintView stint={stint()} />}
          </Each>
          <If when={all().length > most() || !toldAll()}>
            <Act label={t("activity.earlier")} onPress={earlier} class="mt-7 -ml-2.5 self-start" />
          </If>
        </If>
      </Scroll>
    </Sheet>
  );
}

function Nothing() {
  return (
    <View class="mt-3 items-start gap-5">
      <Text class="text-base text-pretty text-muted-foreground">{t("activity.empty")}</Text>
      <If when={!agents().length}>
        <Button label={t("activity.connect…")} icon="bot" onPress={() => openSettings("agents")} />
      </If>
    </View>
  );
}

function StintView(props: { stint: Stint }) {
  return (
    <View class="mt-7">
      <View class="flex-row items-center">
        <View style={{ width: margin() }}>
          <View class="size-9 items-center justify-center rounded-full bg-primary-soft">
            <Icon name="bot" class="size-[18px] tint-primary" />
          </View>
        </View>
        <Text role="header" class="text-base font-semibold text-foreground">
          {assistant(props.stint.agent)}
          <Text class="font-normal text-muted-foreground">{`  ${day(props.stint.at)}`}</Text>
        </Text>
      </View>
      <View class="mt-1 gap-5">
        <Each of={props.stint.batches} key={(batch) => batch.id}>
          {(batch) => <BatchView batch={batch()} />}
        </Each>
      </View>
    </View>
  );
}

/** The conversation something was done to, unless it is gone for good. */
function threadOf({ threadId }: Activity) {
  try {
    return threadId ? engine.thread(threadId).thread : null;
  } catch {
    return null;
  }
}

/** What an assistant wrote, as long as it is not sent. */
const draftOf = ({ draftId }: Activity) => drafts().find(({ id }) => id === draftId);

/** The way back, in words that leave no doubt about what they are for: a bill that was put away is not cancelled by it. */
const backs = ({ verb }: Activity) =>
  tidying.includes(verb)
    ? ({ one: "activity.back", all: "activity.back.all", done: "activity.back.done" } as const)
    : ({ one: "undo", all: "activity.undo.all", done: "activity.undone" } as const);

/** What was done, as whoever did it would say it. */
function sentence(items: Activity[]) {
  const [first] = items;
  // Only the user says no to a draft.
  const verb = first.verb as Exclude<Verb, "decline">;
  switch (verb) {
    case "welcome":
    case "block":
    case "unsubscribe":
    case "sort": {
      // The letters that moved along with a sender are in there too.
      const count = items.filter((item) => verb === "unsubscribe" || !item.threadId).length;
      return t(`activity.did.${verb}`, { name: count > 1 ? t("activity.senders", { count }) : first.who });
    }
    case "draft":
    case "ask":
    case "send": {
      const back = verb === "ask" ? draftOf(first)?.state !== "waiting" : first.undone;
      const now = back ? "draft" : verb;
      return t(`activity.did.${now}`, { what: t(first.threadId ? "activity.reply" : "activity.new"), name: first.who });
    }
  }
  // Only a few are looked at closely. What is not all of one kind, or too many to tell, is just mail.
  const kinds = new Set(items.length > FEW ? [] : items.map((item) => threadOf(item)?.kind));
  const kind = kinds.size === 1 ? [...kinds][0] : undefined;
  const noun = kind === "notice" || kind === "newsletter" || kind === "invitation" ? kind : "letter";
  const what = items.length > 1 ? t(`activity.${noun}`, { count: items.length }) : t(`activity.${noun}.one`);
  return t(`activity.did.${verb}`, { what });
}

function BatchView(props: { batch: Batch }) {
  /** Somebody comes before the letters that moved along with them. */
  const items = computed(() => props.batch.items.toSorted((a, b) => Number(!!a.threadId) - Number(!!b.threadId)));
  const open = signal(false);
  const shown = () => (open() ? items() : items().slice(0, FEW));
  const said = computed(() => spaced(sentence(items())));
  /** The reason as a sentence of its own. A Chinese full stop brings the room after it along. */
  const why = () => {
    const [stop, reason] = [said().at(-1)!, items()[0].reason];
    return reason && (stop === "。" ? "" : " ") + reason + (/[.!?。！？…]$/.test(reason) ? "" : stop);
  };
  const left = () => items().filter((item) => item.undoable && !item.undone);
  /** The commands of which something was taken back already: what is left of those is taken back one by one. */
  const begun = () => new Set(items().flatMap((item) => (item.undone ? item.batch : [])));
  let first!: ViewRef;
  const undo = () => {
    revert([...new Set(left().map((item) => (begun().has(item.batch) ? item.id : item.batch)))]);
    // The button is gone, and must not take the keyboard with it.
    first.focus();
  };
  return (
    <View class="flex-row items-baseline">
      <Text class="text-xs text-muted-foreground" style={{ width: margin() }}>
        {clock(items()[0].at)}
      </Text>
      <View class="min-w-0 flex-1">
        <View class="flex-row items-baseline gap-3">
          <Text class="min-w-0 flex-1 text-base text-pretty text-foreground">
            {said()}
            <Text class="text-muted-foreground">{why()}</Text>
          </Text>
          <If when={items().length > 1 && items().some((item) => item.undoable)}>
            <Act
              label={t(backs(items()[0]).all, { count: left().length })}
              onPress={undo}
              // It takes no room above or below the words, and what it has beside them stays free, so that nothing moves when it goes.
              hidden={left().length < 2}
              class="-my-1 -mr-2.5"
            />
          </If>
        </View>
        <View class="mt-1.5 -mr-2.5 -ml-2">
          <Each of={shown()} key={(item) => item.id}>
            {(item, at) => <ItemView ref={(row) => at() === 0 && (first = row)} item={item()} />}
          </Each>
          <If when={items().length > shown().length}>
            <Act label={t("activity.all")} onPress={() => open.set(true)} class="mt-1 ml-[38px] self-start" />
          </If>
        </View>
      </View>
    </View>
  );
}

/** A letter something was done to, or somebody. */
function ItemView(props: { ref: (row: ViewRef) => void; item: Activity }) {
  let row!: ViewRef;
  const item = () => props.item;
  const thread = computed(() => threadOf(item()));
  const draft = () => draftOf(item());
  const who = () => (thread() ? senders(thread()!) : item().who);
  const about = () => thread()?.subject ?? item().subject;
  /** A letter that was not sent after all is one that was written, and nothing about that was undone. */
  const undone = () => item().undone && !item().draftId;
  /** Not everything leads to a letter: a sender that was blocked does not. */
  const opens = () => Boolean(thread() || draft());
  const open = () =>
    batch(() => {
      const written = draft();
      if (thread()) reveal(thread()!.id);
      else if (written) go("drafts");
      // What waits for a word lies there to be read, and what is only begun is gone on with.
      if (written) (written.state === "waiting" ? show : openDraft)(written);
    });
  const undo = () => {
    revert([item().id]);
    // Here too the button is gone.
    row.focus();
  };
  return (
    <View class="flex-row items-center">
      <View
        ref={(view: ViewRef) => props.ref((row = view))}
        role={opens() ? "button" : undefined}
        accessibilityLabel={aloud(who(), about(), undone() && t(backs(item()).done))}
        focusable={opens() || undone()}
        onPress={() => opens() && open()}
        class={`min-h-10 min-w-0 flex-1 flex-row items-center gap-3 rounded-[10px] pr-2.5 pl-2 transition-colors duration-120 ${opens() ? "hover:bg-hover active:bg-press" : ""} ${focus}`}
      >
        <If
          when={thread()}
          else={
            <If when={item().draftId} else={<Mark name={item().who} class="size-7" textClass="text-xs" />}>
              <Stamp of={draft()?.to[0]?.address || item().who} name={item().who} class="w-7" />
            </If>
          }
        >
          {(thread) => <Sign thread={thread()} />}
        </If>
        <Text
          class={`${about() ? "max-w-[40%]" : "min-w-0 shrink"} text-sm font-medium ${oneLine} ${undone() ? "text-muted-foreground" : "text-foreground"}`}
        >
          {who()}
        </Text>
        <Text class={`min-w-0 flex-1 text-sm text-muted-foreground ${oneLine}`}>{about()}</Text>
        <If when={undone()}>
          <View class="flex-row items-center gap-1.5">
            <Icon name="undo-2" class="size-3.5 tint-faint" />
            <Text class="text-sm text-faint">{t(backs(item()).done)}</Text>
          </View>
        </If>
      </View>
      <If when={draft()}>
        <Act label={t("draft.look")} of={who()} onPress={open} />
      </If>
      <If when={item().undoable && !item().undone}>
        <Act quiet label={t(backs(item()).one)} of={who()} onPress={undo} />
      </If>
    </View>
  );
}

/** A word to press at the end of a line. The pointer takes its blue away, which is hard to read on lit paper at night. */
function Act(props: {
  label: string;
  of?: string;
  quiet?: boolean;
  hidden?: boolean;
  class?: string;
  onPress: () => void;
}) {
  return (
    <View
      role="button"
      accessibilityLabel={aloud(props.label, props.of)}
      accessibilityElementsHidden={props.hidden}
      onPress={props.onPress}
      class={`group h-7 shrink-0 justify-center rounded-full px-2.5 transition-colors duration-120 hover:bg-hover active:bg-press ${focus} ${props.hidden ? "invisible" : ""} ${props.class ?? ""}`}
    >
      <Text
        class={`text-sm font-medium group-hover:text-foreground ${props.quiet ? "text-muted-foreground" : "text-primary"}`}
      >
        {props.label}
      </Text>
    </View>
  );
}
