import {
  batch,
  computed,
  effect,
  fontScale,
  localeSettings,
  Scroll,
  signal,
  Text,
  untracked,
  View,
  type ViewRef,
} from "nsh";
import { t } from "nsh/i18n";
import { desk, RAIL, small, TOP } from "../src/desk";
import { openDraft } from "../src/letters";
import {
  account,
  accounts,
  agents,
  drafts,
  folders,
  go,
  type Page,
  reveal,
  revert,
  take,
  tellMore,
  tidying,
  toldAll,
  work,
} from "../src/mail";
import { type Activity, engine, type Person, type Reading, type Verb } from "../src/native";
import {
  aloud,
  and,
  assistant,
  chinese,
  clock,
  day,
  domainOf,
  human,
  isEverybody,
  marked,
  nameOf,
  senders,
  spaced,
} from "../src/text";
import { openSettings } from "../src/windows";
import { Button } from "../ui/Button";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import { touch } from "../ui/touch";
import { laid } from "./motion";
import { Sheet } from "./Paper";
import { Sign } from "./Sign";
import { Face } from "./Stamp";
import { Who } from "./Who";

/**
 * What an assistant did in one go, whether it took one command or one for each letter, or all that it read meanwhile. It
 * goes by the first of that, for the last is another one whenever more is done.
 */
type Batch = { id: string; items: Activity[] };
/** What one assistant did on one day. */
type Stint = { id: string; agent: string | null; at: number; batches: Batch[] };

/** What an assistant only reads, in the order in which it is told. */
const readings: Reading[] = ["list", "search", "open", "fetch"];
const isRead = (item: Activity) => readings.some((verb) => verb === item.verb);

const TEN_MINUTES = 600_000;
const dayOf = ({ at }: Activity) => new Date(at).toDateString();

/**
 * Whether an assistant did this right before the other: the same thing, for the same reason. What it wrote is told
 * letter by letter, and what it read all at once, until something came of it or the day was over.
 */
const goesWith = (item: Activity, next: Activity) =>
  item.batch === next.batch ||
  (isRead(item)
    ? dayOf(item) === dayOf(next)
    : item.verb === next.verb &&
      item.folder === next.folder &&
      item.reason === next.reason &&
      !item.draftId &&
      next.at - item.at < TEN_MINUTES);

function batches(items: Activity[]): Batch[] {
  const out: Batch[] = [];
  const written = new Set<string>();
  /** Where each assistant is: several may be at work at once, and each reads between the things it does. */
  const last = new Map<string | null, { did?: Batch; read?: Batch }>();
  for (const item of items) {
    // Only the last thing that happened to a letter it wrote is news: first it is a draft, then it waits for a word.
    if (item.draftId && written.has(item.draftId)) continue;
    if (item.draftId) written.add(item.draftId);
    const { did, read } = last.get(item.agent) ?? {};
    const same = isRead(item) ? read : did;
    if (same && goesWith(item, same.items.at(-1)!)) {
      same.items.push(item);
      same.id = item.id;
      continue;
    }
    const begun = { id: item.id, items: [item] };
    out.push(begun);
    last.set(item.agent, isRead(item) ? { did, read: begun } : { did: begun });
  }
  return out;
}

/** By day, and on each day by assistant. */
function stints(all: Batch[]): Stint[] {
  const out: Stint[] = [];
  for (const batch of all) {
    const { agent, at } = batch.items[0];
    const id = `${agent} ${dayOf(batch.items[0])}`;
    const same = out.find((stint) => stint.id === id);
    if (same) same.batches.push(batch);
    else out.push({ id, agent, at, batches: [batch] });
  }
  return out;
}

/** How much is shown before one asks for more: of all that was done, of the letters in one go, and of those that were read. */
const RECENT = 20;
const FEW = 5;
const MANY = 100;

/** What stands beside the words: who did it, and when. The time takes more room with AM and PM. */
const margin = () => Math.max(1, fontScale()) * (localeSettings().hourCycle.startsWith("h1") ? 64 : 48);

/** What assistants did: a note they left on the desk. */
export function Log() {
  const room = () => desk().width - RAIL;
  const width = () => Math.min(680 * Math.max(1, fontScale()), room() - 40);
  const comes = laid(untracked(desk).room.height);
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
        <Told />
      </Scroll>
    </Sheet>
  );
}

/** What stands on it, newest first, each with a way back. On phones and tablets the page has a title already. */
export function Told() {
  const most = signal(RECENT);
  /** All on the days that are here as a whole. Of the first one there may be more to read. */
  const all = computed(() => {
    const first = toldAll() ? null : dayOf(work().at(-1)!);
    return batches(work()).filter(({ items }) => dayOf(items[0]) !== first);
  });
  const shown = computed(() => stints(all().slice(0, most())));
  effect(() => {
    if (all().length < most() && !toldAll()) queueMicrotask(tellMore);
  });
  return (
    <>
      <If when={!touch || !all().length}>
        <Text role="header" class={`text-2xl font-semibold tracking-[-0.01em] text-foreground ${touch ? "mt-6" : ""}`}>
          {t(all().length ? "page.activity" : "empty.activity")}
        </Text>
      </If>
      <If when={all().length} else={<Nothing />}>
        <Each of={shown()} key={(stint) => stint.id}>
          {(stint) => <StintView stint={stint()} />}
        </Each>
        <If when={all().length > most() || !toldAll()}>
          <Act
            label={t("activity.earlier")}
            onPress={() => most.update((now) => now + RECENT)}
            class="mt-7 -ml-2.5 self-start"
          />
        </If>
      </If>
    </>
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
        <Each of={props.stint.batches} key={({ id }) => id}>
          {(batch) => (
            <View class="flex-row items-baseline">
              <Text class="text-xs text-muted-foreground" style={{ width: margin() }}>
                {clock(batch().items[0].at)}
              </Text>
              <View class="min-w-0 flex-1">
                <If when={isRead(batch().items[0])} else={<Done items={batch().items} />}>
                  <Read items={batch().items} />
                </If>
              </View>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}

/** The conversation something was done to, unless it is gone for good. */
function threadOf({ threadId }: Activity) {
  try {
    return threadId ? engine.head(threadId) : null;
  } catch {
    return null;
  }
}

/** What an assistant wrote, as long as it is not sent. */
const draftOf = ({ draftId }: Activity) => drafts().find(({ id }) => id === draftId);

/** The domain something is about, if that is everybody there. */
const domainIn = ({ address }: Activity) => (address && isEverybody(address) ? domainOf(address) : null);

/** Whom something is about, if that is one. */
const personOf = ({ who, address }: Activity): Person | null =>
  address && !isEverybody(address) ? { name: who === address ? "" : who, address } : null;

/** The way back, in words that leave no doubt about what they are for: a bill that was put away is not cancelled by it. */
const backs = ({ verb }: Activity) =>
  tidying.includes(verb)
    ? ({ one: "activity.back", all: "activity.back.all", done: "activity.back.done" } as const)
    : ({ one: "undo", all: "activity.undo.all", done: "activity.undone" } as const);

/** What a name leads to once it is pressed: somebody's card, something else, or the letters it stands for. */
type Lead = Person | (() => void) | "letters" | null;
/** Writes a name into a sentence, and down what it leads to. */
type Name = (name: string, lead: Lead) => string;
/** What an assistant says, with marks around the names in it, and what those lead to, one after the other. */
type Telling = { text: string; leads: Lead[] };

function tell(say: (name: Name) => string): Telling {
  const leads: Lead[] = [];
  const text = say((name, lead) => {
    leads.push(lead);
    return marked(name);
  });
  return { text: spaced(text), leads };
}

/** The way to a folder, unless it is gone. */
function toFolder(name: string) {
  if (!accounts().some((one) => one.folders.includes(name))) return null;
  return () => {
    // It may be one of an account that is not in view.
    if (!folders().includes(name)) account.set(null);
    go("folder", name);
  };
}

/** The way to a conversation, unless that is gone. */
function toThread(item: Activity) {
  const thread = threadOf(item);
  return thread && (() => reveal(thread.id));
}

/** What was done, as whoever did it would say it. */
function whatWasDone(items: Activity[], name: Name) {
  const [first] = items;
  // Only the user says no to a draft.
  const verb = first.verb as Exclude<Verb, Reading | "decline">;
  switch (verb) {
    case "welcome":
    case "block":
    case "prioritize":
    case "deprioritize":
    case "unsubscribe":
    case "sort": {
      const domain = domainIn(first);
      // The letters that moved along with a sender are in there too.
      const count = items.filter((item) => verb === "unsubscribe" || !item.threadId).length;
      const one = () => (count > 1 ? t("activity.senders", { count }) : name(first.who, personOf(first)));
      return t(`activity.did.${verb}`, { name: domain ? t("activity.everybody", { domain }) : one() });
    }
    case "draft":
    case "ask":
    case "send": {
      const back = verb === "ask" ? draftOf(first)?.state !== "waiting" : first.undone;
      const now = back ? "draft" : verb;
      const what = t(first.draftKind === "reply" ? "activity.reply" : "activity.new");
      return t(`activity.did.${now}`, { what, name: name(first.who, personOf(first)) });
    }
  }
  // Only a few are looked at closely. What is not all of one kind, or too many to tell, is just mail.
  const kinds = new Set(items.length > FEW ? [] : items.map((item) => threadOf(item)?.kind));
  const kind = kinds.size === 1 ? [...kinds][0] : undefined;
  const noun = kind === "notice" || kind === "newsletter" || kind === "invitation" ? kind : "letter";
  const what = items.length > 1 ? t(`activity.${noun}`, { count: items.length }) : t(`activity.${noun}.one`);
  const folder = first.folder ? `“${name(first.folder, toFolder(first.folder))}”` : "";
  return t(`activity.did.${verb}`, { what, folder });
}

/** What was read, each once, in the order in which it was. */
function distinct(items: Activity[], verb: Reading) {
  const those = items.filter((item) => item.verb === verb).reverse();
  return [...new Map(those.map((item) => [`${item.threadId} ${item.folder} ${item.subject}`, item])).values()];
}

/** Something that was read, by its name. */
function called(item: Activity, name: Name) {
  const { verb, subject, folder } = item;
  if (verb === "search") return `“${name(subject, () => take({ words: subject, filters: [] }))}”`;
  if (verb === "open") return `“${name(subject || t("draft.untitled"), toThread(item))}”`;
  if (verb === "fetch") return name(subject, toThread(item));
  if (folder) return `“${name(folder, toFolder(folder))}”`;
  const page = subject === "screener" ? "inbox" : (subject as Page);
  const place = t(subject === "screener" ? "part.screener" : `page.${page}`);
  return t("activity.place", { name: name(place, () => go(page)) });
}

/** So many places, searches or files are told by name before one asks for the others. */
const NAMED = 3;

/** What was read, in one sentence: all of it, or only so much as long as there is a way to `more`. */
function whatWasRead(items: Activity[], name: Name, more?: () => void) {
  const did = readings.flatMap((verb) => {
    const those = distinct(items, verb);
    if (!those.length) return [];
    if (verb === "open" && those.length > 1)
      return t("activity.did.open", { what: name(t("activity.letter", { count: those.length }), "letters") });
    const few = more && those.length > NAMED + 1 ? those.slice(0, NAMED) : those;
    const names = few.map((item) => called(item, name));
    if (more && few !== those) names.push(name(t("activity.more", { count: those.length - NAMED }), more));
    return t(`activity.did.${verb}`, { what: and(names) });
  });
  return t("activity.did", { what: chinese() ? did.join("，") : and(did) });
}

/** What an assistant says, where every name can be pressed that leads anywhere. */
function Saying(props: { of: Telling; open?: boolean; onUnfold?: () => void; class: string }) {
  return (
    <Each of={props.of.text.split(/[\u2068\u2069]/)} key="index">
      {(piece, at) => {
        // Every second piece is a name.
        const lead = () => (at() % 2 ? props.of.leads[(at() - 1) / 2] : null);
        const person = () => {
          const to = lead();
          return typeof to === "object" ? to : null;
        };
        const unfolds = () => lead() === "letters";
        const press = () => {
          const to = lead();
          if (typeof to === "function") to();
          else props.onUnfold?.();
        };
        const name = () => (
          <Text
            class={`min-w-0 shrink truncate underline decoration-faint/50 underline-offset-[3px] group-hover:decoration-faint ${props.class}`}
          >
            {piece()}
          </Text>
        );
        return (
          <If when={lead()} else={piece()}>
            <If
              when={person()}
              else={
                <View
                  role={unfolds() ? "button" : "link"}
                  accessibilityState={unfolds() ? { expanded: props.open } : undefined}
                  onPress={press}
                  class={`group -mx-1.5 -my-0.5 max-w-[94%] flex-row items-center gap-0.5 rounded-[7px] px-1.5 py-0.5 hover:bg-hover active:bg-press ${focus}`}
                >
                  {name()}
                  <If when={unfolds()}>
                    <Icon
                      name="chevron-down"
                      class={`size-3.5 transition-transform duration-180 motion-reduce:transition-none ${props.open ? "rotate-180" : ""}`}
                    />
                  </If>
                </View>
              }
            >
              {(person) => (
                <Who is={person()} class="group">
                  {name()}
                </Who>
              )}
            </If>
          </If>
        );
      }}
    </Each>
  );
}

/** What an assistant read, in a lower voice than what it did, and which letters that were once one asks. */
function Read(props: { items: Activity[] }) {
  const all = signal(false);
  const more = () => all.set(true);
  const said = computed(() => tell((name) => whatWasRead(props.items, name, all() ? undefined : more)));
  const letters = computed(() => distinct(props.items, "open").reverse());
  /** How many of them show. */
  const most = signal(0);
  return (
    <>
      <Text class="text-sm text-pretty text-muted-foreground">
        <Saying of={said()} open={most() > 0} onUnfold={() => most.update((now) => (now ? 0 : MANY))} class="text-sm" />
      </Text>
      <If when={most()}>
        <View class="mt-1.5 -mr-2.5 -ml-2">
          <Each of={letters().slice(0, most())} key={({ id }) => id}>
            {(item) => <ItemView item={item()} />}
          </Each>
          <If when={letters().length > most()}>
            <Act
              label={t("activity.earlier")}
              onPress={() => most.update((now) => now + MANY)}
              class="mt-1 ml-[38px] self-start"
            />
          </If>
        </View>
      </If>
    </>
  );
}

/** What it did, and why, with every letter and everybody it did that to. */
function Done(props: { items: Activity[] }) {
  /** A whole domain comes before those who write from there, and somebody before the letters that moved along with them. */
  const rank = (item: Activity) => (item.threadId ? 2 : domainIn(item) ? 0 : 1);
  const items = computed(() => props.items.toSorted((a, b) => rank(a) - rank(b)));
  const open = signal(false);
  const shown = () => (open() ? items() : items().slice(0, FEW));
  const said = computed(() => tell((name) => whatWasDone(items(), name)));
  /** The reason as a sentence of its own. A Chinese full stop brings the room after it along. */
  const why = () => {
    const [stop, reason] = [said().text.at(-1)!, items()[0].reason];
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
    <>
      <View class="flex-row items-baseline gap-3">
        <Text class="min-w-0 flex-1 text-base text-pretty text-foreground">
          <Saying of={said()} class="text-base" />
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
    </>
  );
}

/** A letter something was done to, or somebody. */
function ItemView(props: { ref?: (row: ViewRef) => void; item: Activity }) {
  let row!: ViewRef;
  const known = (view: ViewRef) => props.ref?.((row = view));
  const item = () => props.item;
  const thread = computed(() => threadOf(item()));
  const draft = () => draftOf(item());
  const person = () => (item().threadId || item().draftId ? null : personOf(item()));
  const domain = () => domainIn(item());
  const who = () => {
    if (thread()) return senders(thread()!);
    return domain() ? t("who.everybody", { domain: domain()! }) : item().who;
  };
  const about = () => thread()?.subject ?? (domain() ? "" : item().subject);
  /** A letter that was not sent after all is one that was written, and nothing about that was undone. */
  const undone = () => item().undone && !item().draftId;
  const opens = () => Boolean(thread() || draft());
  /** What became of it since, or when it was read. */
  const now = () => {
    if (undone()) return t(backs(item()).done);
    if (!opens() && !person() && !domain()) return t("activity.gone");
    return isRead(item()) ? clock(item().at) : "";
  };
  const open = () =>
    batch(() => {
      const written = draft();
      if (thread()) reveal(thread()!.id);
      else if (written) go("drafts");
      if (written) openDraft(written);
    });
  const undo = () => {
    revert([item().id]);
    // Here too the button is gone.
    row.focus();
  };
  const ink = () => (undone() ? "text-muted-foreground" : "text-foreground");
  const end = () => (
    <If when={now()}>
      <View class="flex-row items-center gap-1.5">
        <If when={undone()}>
          <Icon name="undo-2" class="size-3.5 tint-faint" />
        </If>
        <Text class="text-sm text-faint">{now()}</Text>
      </View>
    </If>
  );
  return (
    <View class="flex-row items-center">
      <If
        when={person()}
        else={
          <View
            ref={known}
            role={opens() ? "button" : undefined}
            accessibilityLabel={aloud(who(), about(), now())}
            focusable={opens() || undone()}
            onPress={() => opens() && open()}
            class={`min-h-10 min-w-0 flex-1 flex-row items-center gap-3 rounded-[10px] pr-2.5 pl-2 transition-colors duration-120 ${opens() ? "hover:bg-hover active:bg-press" : ""} ${focus}`}
          >
            <If
              when={thread()}
              else={
                <Face
                  of={item().draftId ? draft()?.to[0]?.address || item().who : undefined}
                  name={domain() ?? item().who}
                  machine={!item().draftId}
                  size={28}
                />
              }
            >
              {(thread) => <Sign thread={thread()} />}
            </If>
            <If
              when={small()}
              else={
                <>
                  <Text class={`${about() ? "max-w-[40%]" : "min-w-0 shrink"} truncate text-sm font-medium ${ink()}`}>
                    {who()}
                  </Text>
                  <Text class="min-w-0 flex-1 truncate text-sm text-muted-foreground">{about()}</Text>
                </>
              }
            >
              <View class="min-w-0 flex-1 py-1.5">
                <Text class={`truncate text-sm font-medium ${ink()}`}>{who()}</Text>
                <If when={about()}>
                  <Text class="truncate text-small text-muted-foreground">{about()}</Text>
                </If>
              </View>
            </If>
            {end()}
          </View>
        }
      >
        {(person) => (
          <View class="min-h-10 min-w-0 flex-1 flex-row items-center justify-between gap-3 pr-2.5 pl-2">
            <Who
              ref={known}
              is={person()}
              label={aloud(nameOf(person()), person().address, now())}
              class="gap-3 py-1.5"
            >
              <Face
                of={person().address}
                name={nameOf(person())}
                machine={!human(engine.contact(person().address)?.kind ?? "person")}
                size={28}
              />
              <View class={`min-w-0 shrink ${small() ? "" : "flex-row items-center gap-3"}`}>
                <Text class={`min-w-0 shrink truncate text-sm font-medium ${ink()}`}>{nameOf(person())}</Text>
                <If when={person().name}>
                  <Text class={`min-w-0 shrink truncate text-muted-foreground ${small() ? "text-small" : "text-sm"}`}>
                    {person().address}
                  </Text>
                </If>
              </View>
            </Who>
            {end()}
          </View>
        )}
      </If>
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
      hitSlop={touch ? 8 : 0}
      class={`group min-h-7 shrink-0 justify-center rounded-full px-2.5 transition-colors duration-120 hover:bg-hover active:bg-press ${focus} ${props.hidden ? "invisible" : ""} ${props.class ?? ""}`}
    >
      <Text
        class={`text-sm font-medium group-hover:text-foreground ${props.quiet ? "text-muted-foreground" : "text-primary"}`}
      >
        {props.label}
      </Text>
    </View>
  );
}
