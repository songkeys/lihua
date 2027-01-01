import {
  batch,
  cleanup,
  computed,
  effect,
  fontScale,
  type InputRef,
  type JSX,
  keymap,
  Scroll,
  type ScrollRef,
  type Signal,
  signal,
  Text,
  untracked,
  View,
  type ViewRef,
} from "nsh";
import { Input } from "nsh/base";
import { t } from "nsh/i18n";
import { low, pushed, small } from "../src/desk";
import { attach, attachDropped, attachItems, type Drop } from "../src/files";
import { askReminder, askSendTime } from "../src/later";
import {
  about,
  ahead,
  answered,
  complete,
  discard,
  type Field,
  isAnswer,
  lacking,
  type Letter,
  newcomers,
  optional,
  plan,
  popOut,
  ready,
  remind,
  save,
  send,
  stray,
  takeOff,
  toEnd,
  unaware,
  writing,
} from "../src/letters";
import { accountOf, accounts, filed, glide, Here, type Leaving, leaving, signatures } from "../src/mail";
import { setSettles, settles } from "../src/prefs";
import { keyOf } from "../src/shortcuts";
import { signatureOf, signs, titleOf } from "../src/signatures";
import { aloud, assistant, chinese, listed, moment, nameOf, spaced, to } from "../src/text";
import { openSettings, paletteOpen, windowHere } from "../src/windows";
import { Button, IconButton } from "../ui/Button";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import { type Items, MenuButton } from "../ui/Menu";
import type { IconName } from "../ui/icons";
import { Lead } from "../ui/Lead";
import { askedIn } from "../ui/Panel";
import { Select } from "../ui/Select";
import { touch } from "../ui/touch";
import { onceTyped, typing } from "../ui/typing";
import { LetterFiles } from "./LetterFiles";
import { unfold } from "./motion";
import { Signed } from "./Outgoing";
import { serif } from "./Paper";
import { Recipients } from "./Recipients";
import { Postage } from "./Stamp";
import { Formats, Writing } from "./Writing";

/** A stamp lies in the corner, as on an envelope: as far from the edge above it as from the one beside it. */
export const CORNER = "absolute top-3.5 right-3.5";
/** What the first line under it has to leave free then, where the margin has no room for all of the stamp. */
const besideStamp = (margin: number) => (margin < 88 ? 104 - margin : 0);

/**
 * The page of a letter that goes out: what it is and a way to put it away, its words, and under them what can be done
 * with it.
 */
export function Page(props: {
  crown: JSX.Element;
  /** Whether what can be done stands beside what it is, for the words to have all of what little height there is. */
  flat?: boolean;
  /** What stands between the words and the foot, whatever is scrolled. */
  under?: JSX.Element;
  foot: JSX.Element;
  children: JSX.Element;
  /** Tells how high it would be with all it says in view. */
  onHeight?: (height: number) => void;
  /** It is there to be read: where it goes on below, it says so. */
  reads?: boolean;
  /** The rest of the page, from the last word on, is the letter's too: what a press on it does. */
  onRest?: () => void;
  /** What becomes of files that are let go over its paper, and not over what stands at its foot. */
  onDrop?: (drop: Drop) => void;
  /** Whether the place for its stamp is seen before it is sent, and whether the stamp comes down on it now. */
  stamped?: boolean;
  paid?: boolean;
  /** Whether it is on its way. All that is seen of it then is paper, words and a stamp. */
  gone?: boolean;
  /** How far from the edges its words begin: as far as those of the letter it lies under. */
  margin?: number;
}) {
  const at = Here();
  const margin = () => props.margin ?? at.desk().letter.margin;
  const tools = () => `shrink-0 transition-opacity duration-100 ${props.gone ? "opacity-0" : ""}`;
  let scroll!: ScrollRef;
  let top = 0;
  const [head, words, foot, view, end] = [signal(0), signal(0), signal(0), signal(0), signal(false)];
  const look = () => end.set(top + view() > words() - 12);
  /** Whether it goes on below what is in view, where that has to be said. */
  const more = () => props.reads && words() > view() + 12 && !end();
  const height = (of: Signal<number>) => (e: { bounds: { size: { height: number } } }) => {
    of.set(e.bounds.size.height);
    look();
    if (head() && words() && foot()) props.onHeight?.(head() + words() + foot());
  };
  return (
    <View class="flex-1">
      <View class={`flex-row items-center ${tools()}`} onLayout={height(head)}>
        <View class="min-w-0 flex-1">{props.crown}</View>
        <If when={props.flat}>
          <View class="max-w-4/5" style={{ paddingRight: margin() - 10 }}>
            {props.foot}
          </View>
        </If>
      </View>
      <View class="min-h-0 flex-1" onFileDrop={props.onDrop}>
        <Scroll
          ref={scroll}
          class="flex-1"
          contentClass="min-h-full"
          contentStyle={{ paddingHorizontal: margin() }}
          fadingEdgeLength={{ start: 8, end: more() ? 56 : 18 }}
          keyboardDismissMode="interactive"
          keyboardShouldPersistTaps="handled"
          onLayout={height(view)}
          onScroll={(e) => {
            top = e.offset.y;
            look();
          }}
        >
          <View class="pt-1 pb-4 text-pretty" onLayout={height(words)}>
            {props.children}
            <If when={props.flat}>{props.under}</If>
          </View>
          <If when={props.onRest}>
            {(run) => (
              <View class="-mt-4 min-h-4 flex-1 cursor-text" focusable={false} accessible={false} onPress={run()} />
            )}
          </If>
        </Scroll>
        <If when={more() && !props.gone}>
          <View class="pointer-events-box-none absolute inset-x-0 bottom-1.5 items-center">
            <Button
              small
              kind="blue"
              icon="chevron-down"
              label={t("more.below")}
              onPress={() => scroll.scrollTo({ y: top + 0.85 * view(), animated: true })}
              class="border-0 bg-blue shadow-md ring-1 ring-blue-line"
            />
          </View>
        </If>
      </View>
      <If when={!props.flat}>
        <View
          class="@container shrink-0 pt-1 pb-3"
          style={{ paddingLeft: margin(), paddingRight: margin() - 10 }}
          onLayout={height(foot)}
        >
          {props.under}
          <View class={tools()}>{props.foot}</View>
        </View>
      </If>
      <View
        class={`pointer-events-none ${CORNER} transition-opacity duration-80 ${props.stamped || props.paid ? "" : "opacity-0"}`}
      >
        <Postage paid={props.paid ?? false} />
      </View>
    </View>
  );
}

/**
 * The first line of a blue sheet: what it is, and in the corner before it the way to put it away, and the way out into a
 * window of its own. The pointer comes from the list and goes back there, so that is the near corner.
 */
export const Crown = (props: {
  margin?: number;
  onClose?: () => void;
  onPopOut?: () => void;
  children: JSX.Element;
}) => {
  const at = Here();
  const margin = () => props.margin ?? at.desk().letter.margin;
  /** What the buttons take there. */
  const corner = () => (props.onPopOut ? 86 : 54);
  const close = { icon: "x", label: t("close"), shortcut: "escape" } as const;
  return (
    <View
      class={`shrink-0 flex-row items-center pt-1.5 ${touch ? "min-h-[54px] pb-1.5" : "min-h-12"}`}
      // Where the margin is too narrow for them, only this line makes room.
      style={{
        paddingLeft: (props.onClose ? Math.max(margin(), corner()) : margin()) + pushed(),
        paddingRight: margin(),
      }}
    >
      <If when={props.onClose}>
        {(run) => (
          <If
            when={props.onPopOut}
            else={
              <IconButton
                blue
                {...close}
                onPress={() => run()()}
                class={`absolute top-[9px] ${pushed() ? "left-[62px]" : "left-2.5"}`}
              />
            }
          >
            {(popOut) => (
              <View role="group" class={`absolute top-[11px] left-2.5 flex-row gap-0.5 ${capsule}`}>
                <IconButton blue small {...close} onPress={() => run()()} />
                <IconButton
                  blue
                  small
                  icon="external-link"
                  label={t("act.window")}
                  shortcut={keyOf("window")}
                  onPress={() => popOut()()}
                />
              </View>
            )}
          </If>
        )}
      </If>
      <View class="min-w-0 flex-1 flex-row flex-wrap items-center gap-x-3">{props.children}</View>
    </View>
  );
};

/** What holds some buttons on blue paper that belong together. */
export const capsule = "rounded-full bg-blue-ink/10 p-[3px]";

/** What a letter is, over its words. `from` names what these words were before. */
export const Kind = (props: { icon: IconName; bad?: boolean; from?: string; children: string }) => (
  <View sharedElement={props.from} sharedTransition={unfold} class="max-w-full flex-row gap-2 self-start">
    <Lead class="text-sm">
      <Icon name={props.icon} class={props.bad ? "tint-destructive" : "tint-blue-ink"} />
    </Lead>
    <Text class={`min-w-0 shrink text-sm font-medium ${props.bad ? "text-destructive" : "text-blue-ink"}`}>
      {props.children}
    </Text>
  </View>
);

/** What a new letter grows out of, and goes back into: the paper of the button that starts one. */
export const BLANK = "blank";
/** What that shares with the page it opens into. One that was sent off does not come back there. */
export const shared = (what: string) => (leaving().length ? undefined : what);

const kinds = {
  new: ["square-pen", "compose.new"],
  reply: ["reply", "act.reply"],
  forward: ["forward", "act.forward.word"],
} as const;

/** A letter while it is written, and until it is gone from there. */
export function Composer(props: {
  letter: Letter;
  /** What stands in the first line instead of what it is. */
  crown?: JSX.Element;
  onClose?: () => void;
  margin?: number;
  leaves?: Leaving;
}) {
  const at = Here();
  const { letter } = props;
  const icon = () => kinds[letter.kind()][0];
  const kind = () => kinds[letter.kind()][1];
  const margin = () => props.margin ?? at.desk().letter.margin;
  /** An answer has its people already. They can be changed once somebody wants to, or has to. */
  const wanted = signal(letter.bcc().length > 0);
  const people = computed<boolean>(
    (before = false) =>
      before || !isAnswer(letter) || wanted() || letter.lacks() === "people" || letter.lacks() === "address",
  );
  const change = () => {
    glide();
    wanted.set(true);
  };
  /** Where nothing is said yet either, whom it goes to comes first. */
  const blank = !letter.to().length && !letter.body();
  /** Whoever asks for them wants to change them. */
  const asked = !untracked(people);
  /** Whom an answer goes to is all there is to say of it. */
  const plain = () => letter.kind() === "reply" && !props.crown && !people();
  const goOn = () => letter.editor.focus();
  keepSaved(letter);
  effect(() => void (letter.lacks() === "words" && goOn()));
  return (
    <View class="flex-1" onFileDrop={(e) => void attachDropped(letter, e)}>
      <Page
        flat={low()}
        margin={margin()}
        stamped={letter.kind() === "new" && !low()}
        paid={props.leaves?.paid}
        gone={props.leaves !== undefined}
        onRest={goOn}
        onDrop={(drop) => {
          toEnd(letter);
          void attachDropped(letter, drop, true);
        }}
        crown={
          <Crown
            margin={margin()}
            onClose={props.onClose}
            onPopOut={touch || letter.place() === "window" ? undefined : () => popOut(letter)}
          >
            {props.crown}
            <If when={!props.crown}>
              <If when={!plain()} else={<Whom letter={letter} onPress={change} class="my-[7px]" />}>
                <Kind icon={icon()} from={letter.kind() === "new" && !letter.kept() ? `${BLANK} word` : undefined}>
                  {letter.agent ? t("draft.with", { agent: assistant(letter.agent) }) : t(kind())}
                </Kind>
              </If>
            </If>
          </Crown>
        }
        under={<LetterFiles letter={letter} class={low() ? "pt-4" : ""} />}
        foot={<Actions letter={letter} gone={props.leaves !== undefined} />}
      >
        <If when={people()} else={props.crown && <Whom letter={letter} onPress={change} />}>
          <Fields
            letter={letter}
            autoFocus={blank || asked}
            short={letter.kind() === "new" && !low() ? besideStamp(margin()) : 0}
          />
        </If>
        <Unaware letter={letter} />
        <Writing on={letter} autoFocus={!blank} class={people() ? "mt-4" : props.crown ? "mt-2.5" : "mt-1"} />
        <Signature letter={letter} onPress={goOn} />
        <If when={letter.kind() === "forward"}>
          <Text class="pt-5 text-sm text-blue-ink/80">{t("compose.forwarded")}</Text>
        </If>
      </Page>
    </View>
  );
}

/** Whom an answer goes to and from which address, in one line. Whoever presses on it can change that. */
function Whom(props: { letter: Letter; onPress: () => void; class?: string }) {
  const { letter } = props;
  const original = untracked(() => answered(letter));
  const them = () => [...letter.to(), ...letter.cc()];
  const said = () => to(listed(them().map(nameOf)));
  /** Whoever is not on the letter it answers is told by address: the name alone could pass for somebody else's. */
  const others = () => newcomers(them(), original).filter(({ name }) => name);
  return (
    <View class="max-w-full flex-row flex-wrap items-center gap-x-3">
      <View
        role="button"
        accessibilityLabel={said()}
        accessibilityHint={t("compose.people")}
        onPress={props.onPress}
        class={`-ml-2 min-h-7 min-w-0 shrink flex-row items-center gap-1 rounded-[14px] px-2 py-1 transition-colors duration-120 hover:bg-blue-line ${focus} ${props.class ?? ""}`}
      >
        <Text class="min-w-0 shrink text-sm font-semibold text-blue-ink">{said()}</Text>
        <Icon name="chevron-down" class="size-3.5 tint-blue-ink/80" />
      </View>
      <If when={others().length}>
        <Text class="text-sm text-blue-ink select-text">{listed(others().map(({ address }) => address))}</Text>
      </If>
      <From letter={letter} />
    </View>
  );
}

/** Says that an answer tells others too that the user got the letter, where nobody knows that, and takes them off it. */
function Unaware(props: { letter: Letter }) {
  const { letter } = props;
  const original = untracked(() => answered(letter));
  const them = () => unaware(letter, original);
  const only = () => [...letter.to(), ...letter.cc(), ...letter.bcc()].filter((who) => !them().includes(who));
  const spare = () => {
    glide();
    takeOff(letter, them());
  };
  return (
    <If when={them().length}>
      <View class="mt-2 mb-1.5 max-w-full flex-row flex-wrap items-center gap-x-3 gap-y-1.5 self-start rounded-[6px] bg-blue-ink/[0.08] px-2.5 py-1.5">
        <View class="min-w-0 shrink flex-row gap-2">
          <Lead class="text-small">
            <Icon name="eye" class="size-3.5 tint-blue-ink" />
          </Lead>
          <Text class="min-w-0 shrink text-pretty text-small text-blue-ink">{t("compose.unaware")}</Text>
        </View>
        <If when={only().length}>
          <Button
            small
            kind="blue"
            label={spaced(t("compose.unaware.only", { name: listed(only().map(nameOf)) }))}
            onPress={spare}
          />
        </If>
      </View>
    </If>
  );
}

/** What stands beside a field grows with the text only so far, or there would be no room for what one writes. */
const AT_MOST = 1.4;
const besides = () => Math.min(fontScale(), AT_MOST);

/**
 * One line at the head of a letter, as on a form: what it is for, and what is filled in, below that of the others. A press
 * anywhere on it leads to its field.
 */
const Line = (props: { label: string; short?: number; onPress?: () => void; children: JSX.Element }) => (
  <View
    accessible={false}
    focusable={false}
    onPress={props.onPress}
    class="min-h-11 flex-row items-start border-b border-blue-ink/30 transition-colors duration-120 focus-within:border-primary"
    style={{ marginRight: props.short }}
  >
    <View class="h-11 shrink-0 justify-center pr-2.5" style={{ minWidth: (chinese() ? 44 : 62) * besides() }}>
      <Text maxFontSizeMultiplier={AT_MOST} class="text-sm text-blue-ink/85">
        {props.label}
      </Text>
    </View>
    {props.children}
  </View>
);

/** Whom it goes to, from which address, and what it is about. The first line is so much `short` of the others. */
function Fields(props: { letter: Letter; autoFocus: boolean; short: number }) {
  const { letter } = props;
  const copies = signal(letter.cc().length + letter.bcc().length > 0);
  const asked = !copies();
  const more = () => {
    glide();
    copies.set(true);
  };
  const inputs: { [field in Field | "subject"]?: InputRef } = {};
  /** Tab and Return go from the people on to the subject, over what is seldom needed between them. */
  const on = () => (inputs.subject ?? letter.editor).focus();
  return (
    <View>
      <Line label={t("compose.to")} short={props.short} onPress={() => inputs.to?.focus()}>
        <Recipients
          ref={(input) => (inputs.to = input)}
          letter={letter}
          field="to"
          label={t("compose.to")}
          autoFocus={props.autoFocus}
          onTab={copies() ? undefined : on}
          onDone={on}
        />
        <If when={!copies()}>
          <View
            class={`mt-2 min-h-7 justify-center rounded-[7px] px-1.5 transition-colors duration-120 hover:bg-blue-line ${focus}`}
            role="button"
            accessibilityLabel={t("compose.copies")}
            onPress={more}
          >
            <Text maxFontSizeMultiplier={AT_MOST} class="text-sm text-blue-ink/85">
              {t("compose.copies")}
            </Text>
          </View>
        </If>
      </Line>
      <If when={copies()}>
        <Line label={t("compose.cc")} onPress={() => inputs.cc?.focus()}>
          <Recipients
            ref={(input) => (inputs.cc = input)}
            letter={letter}
            field="cc"
            label={t("compose.cc")}
            autoFocus={asked}
            onDone={on}
          />
        </Line>
        <Line label={t("compose.bcc")} onPress={() => inputs.bcc?.focus()}>
          <Recipients
            ref={(input) => (inputs.bcc = input)}
            letter={letter}
            field="bcc"
            label={t("compose.bcc")}
            onDone={on}
          />
        </Line>
      </If>
      <If when={addresses(letter).length > 1}>
        <Line label={t("compose.from")}>
          <Address letter={letter} />
        </Line>
      </If>
      <If when={!isAnswer(letter)}>
        <Line label={t("compose.subject")} onPress={() => inputs.subject?.focus()}>
          <Subject ref={(input) => (inputs.subject = input)} letter={letter} />
        </Line>
      </If>
    </View>
  );
}

/** What it is about, in as many lines as that takes. */
function Subject(props: { ref: (input: InputRef) => void; letter: Letter }) {
  const { letter } = props;
  let input!: InputRef;
  const tall = signal(26);
  effect(() => void (letter.lacks() === "subject" && input?.focus()));
  return (
    <Input
      ref={(made: InputRef) => props.ref((input = made))}
      {...typing}
      multiline
      scrollbar={false}
      submitBehavior="submit"
      onSubmit={() => letter.editor.focus()}
      returnKeyType="next"
      value={letter.subject()}
      onChange={(e) => letter.subject.set(e.value.replace(/\s*[\n\t]\s*/g, " "))}
      onContentSizeChange={(e) => tall.set(Math.max(26, Math.ceil(e.size.height)))}
      accessibilityLabel={t("compose.subject")}
      placeholder={t("compose.subject.hint")}
      style={{ height: tall() }}
      class={`my-[9px] min-w-0 flex-1 ${serif} text-xl font-semibold text-blue-ink caret-primary placeholder:text-blue-ink/75`}
    />
  );
}

/** Saves a letter a moment after the last change to it, and when it leaves the screen. */
function keepSaved(letter: Letter) {
  effect(() => {
    save.watch(letter);
    const timer = setTimeout(() => save(letter), 700);
    return () => clearTimeout(timer);
  });
  cleanup(() => save(letter));
}

/** The addresses a letter can go out from. An answer stays in the account it came to. */
const addresses = (letter: Letter) =>
  accounts()
    .filter(({ id }) => letter.kind() !== "reply" || id === letter.accountId())
    .flatMap(({ id, email, label, aliases, color }) =>
      [email, ...aliases].map((address) => ({
        value: `${id} ${address}`,
        title: label === address ? address : `${label}　${address}`,
        dot: `bg-account-${color + 1}`,
      })),
    );

/** The one it goes out from, to be changed there. */
function Address(props: { letter: Letter }) {
  const { letter } = props;
  const choose = (value: string) => {
    const [accountId, address] = value.split(" ");
    batch(() => {
      letter.anyone = false;
      letter.accountId.set(accountId);
      letter.from.set(address);
    });
  };
  return (
    <View class={`${touch ? "my-0.5 -ml-3" : "my-1.5 -ml-2.5"} min-w-0 flex-1 items-start`}>
      <Select
        blue
        label={t("compose.from.label")}
        value={`${letter.accountId()} ${letter.from()}`}
        options={addresses(letter)}
        onChange={choose}
      />
    </View>
  );
}

/** Which mailbox an answer goes out from, for whoever has several. Of several addresses there one can be chosen. */
const From = (props: { letter: Letter }) => (
  <If
    when={addresses(props.letter).length > 1}
    else={<Sender accountId={props.letter.accountId()} from={props.letter.from()} />}
  >
    <View class="flex-row items-center gap-2">
      <Text class="text-sm text-blue-ink/85">{t("compose.from")}</Text>
      <Address letter={props.letter} />
    </View>
  </If>
);

/** The address a letter goes out from, where the user has more than one mailbox to mix up. */
export const Sender = (props: { accountId: string; from: string }) => (
  <If when={accounts().length > 1 ? accountOf(props.accountId) : undefined}>
    {(account) => (
      <View class="flex-row items-center gap-2">
        <View class={`size-2 rounded-full bg-account-${account().color + 1}`} />
        <Text class="min-w-0 shrink truncate text-sm text-blue-ink/85">
          {t("compose.sender", { from: props.from })}
        </Text>
      </View>
    )}
  </If>
);

/** Whether a conversation is one that an answer can settle. */
const toSettle = (threadId: string | null) => {
  const thread = about(threadId)?.thread;
  return thread !== undefined && !filed(thread);
};

/** How long a letter has to lie there before it can be dealt with: the second press of two is for the one before it. */
export const LAIN = 700;

/** When a letter is back if nobody has answered it, to be changed or taken off as long as it is written. */
export function Reminder(props: { at: number; onPress?: (by: ViewRef) => void; onDrop?: () => void }) {
  let view!: ViewRef;
  const words = () => t("remind.back", { time: moment(props.at, true) });
  return (
    <View class="min-h-8 max-w-full flex-row rounded-[8px] bg-blue-line">
      <View
        ref={(it) => (view = it)}
        role={props.onPress && "button"}
        accessibilityLabel={words()}
        onPress={props.onPress && (() => props.onPress!(view))}
        class={`min-w-0 shrink flex-row items-center gap-2 rounded-[8px] px-2.5 ${props.onPress ? `active:opacity-70 ${focus}` : ""}`}
      >
        <Icon name="alarm-clock" class="size-3.5 tint-blue-ink" />
        <Text class="min-w-0 shrink truncate text-small text-blue-ink">{words()}</Text>
      </View>
      <If when={props.onDrop}>
        {(drop) => <IconButton blue small icon="x" label={t("remind.drop")} onPress={() => drop()()} class="m-0.5" />}
      </If>
    </View>
  );
}

/**
 * Sends a letter. One that answers a conversation usually settles it, and says so in words the user can turn off. ⌘↩
 * does the same, and with Shift the other of the two.
 */
export function SendRow(props: {
  /** The conversation it answers, if it does. */
  answers: string | null;
  label?: string;
  icon?: IconName;
  /** Whether there is something missing that it does not go without. Whoever presses all the same is told what. */
  pale?: boolean;
  onSend: (done: boolean) => void;
  /** Whether it was sent, and stays as it was only for as long as it is seen. */
  gone: boolean;
  /** Whether the keys are for something else that is written now. */
  idle?: boolean;
  /** When it is back if nobody answers, which it waits for then, and what there is to change that. */
  remindAt?: number;
  onRemind?: (by: ViewRef) => void;
  onForget?: () => void;
  /** Whether what becomes of the letter it answers is said elsewhere, for want of room. */
  brief?: boolean;
  children?: JSX.Element;
}) {
  const answers = computed<boolean>((before = false) => (props.gone ? before : toSettle(props.answers)));
  const settling = (yes: boolean) => answers() && !props.remindAt && yes;
  const idle = computed(() => props.idle ?? false);
  /** When the keys came to be for this one. */
  let since = 0;
  effect(() => void (idle() || (since = Date.now())));
  const go = (done: boolean) => Date.now() - since > LAIN && props.onSend(done);
  const window = windowHere();
  /** Whether something else in its window has the keys. */
  const covered = () => askedIn(window) || (window === "main" && paletteOpen());
  const by = (other: boolean) => () => {
    if (props.gone || idle() || covered()) return;
    go(settling(settles() !== other));
  };
  keymap.bind({ "mod+enter": by(false), "mod+shift+enter": by(true) }, { when: "always", overFocused: true });
  /** When it is back if nobody answers. */
  const Back = () => (
    <If when={props.remindAt}>{(at) => <Reminder at={at()} onPress={props.onRemind} onDrop={props.onForget} />}</If>
  );
  return (
    <>
      <If when={props.brief && props.remindAt}>
        <View class="items-start">
          <Back />
        </View>
      </If>
      {/* The word that sends lies where the one that opened the sheet did, and comes first for the keys. */}
      <View class="flex-row-reverse flex-wrap-reverse items-center gap-x-1 gap-y-1.5">
        <Button
          kind="primary"
          icon={props.icon ?? "send"}
          label={props.label ?? t("compose.send")}
          shortcut="mod+enter"
          onPress={() => go(settling(settles()))}
          class={`ml-1.5 ${props.pale ? "opacity-45" : ""}`}
        />
        <If when={!props.brief}>
          <If when={props.remindAt} else={answers() && <Settles />}>
            <Back />
          </If>
        </If>
        <View class="mr-auto -ml-2 flex-row items-center">{props.children}</View>
      </View>
    </>
  );
}

/** Whether an answer settles the letter it is for, in words, to be turned off there. */
const Settles = () => (
  <View
    role="checkbox"
    accessibilityLabel={t("compose.settle")}
    accessibilityState={{ checked: settles() }}
    onPress={() => setSettles(!settles())}
    class={`min-h-7 flex-row items-center gap-2 rounded-[6px] pr-1.5 ${focus}`}
  >
    <View
      class={`size-4 items-center justify-center rounded-[4.5px] border transition-colors duration-120 ${settles() ? "border-primary bg-primary" : "border-blue-ink/65"}`}
    >
      <Icon name="check" class={`size-3 tint-primary-foreground ${settles() ? "" : "opacity-0"}`} />
    </View>
    <Text class="shrink text-small text-blue-ink">{t("compose.settle")}</Text>
  </View>
);

function Actions(props: { letter: Letter; gone: boolean }) {
  const at = Here();
  const window = windowHere();
  const { letter } = props;
  let later!: ViewRef;
  let remindMe!: ViewRef;
  let more!: ViewRef;
  const formats = signal(false);
  /** One that was only taken out again leaves when it was to, and says so. */
  const planned = () => (plan(letter) ? t("later.send.take", { time: moment(plan(letter)!, true) }) : undefined);
  /** Does something with it as soon as it is all there. A phone asks for what is missing before the keyboard goes. */
  const whole = (run: () => void) => {
    if (touch && lacking(letter).length) return void (complete(letter) && onceTyped(run));
    onceTyped(() => void (complete(letter) && run()));
  };
  const askLater = (by: ViewRef) => whole(() => void askSendTime((at) => send(letter, { at }), by, window));
  const askWhen = (by: ViewRef) => askReminder((at) => remind(letter, at), by, window);
  /** Whether all of it has to be in one line: on a phone, and on a tablet under a letter that is hardly wider. */
  const brief = () => small() || (touch && isAnswer(letter) && at.desk().letter.width < 540 * fontScale());
  /** What there is no room for then beside the word that sends. It is said in words. */
  const rest = (): Items => [
    [
      { icon: "calendar-clock", label: t("compose.sendLater…"), onSelect: () => askLater(more) },
      { icon: "alarm-clock", label: t("act.remind…"), onSelect: () => askWhen(more) },
    ],
    isAnswer(letter) && toSettle(letter.threadId) && !ahead(letter.remindAt())
      ? [{ label: t("compose.settle"), checked: settles(), onSelect: () => setSettles(!settles()) }]
      : [],
    [{ icon: "trash-2", label: t("compose.discard"), destructive: true, onSelect: () => discard(letter) }],
  ];
  return (
    <View class={low() ? "flex-row items-center justify-end gap-2" : "gap-1.5"}>
      <If when={letter.lacks()}>
        {(lack) => (
          <View role="alert" class={`flex-row items-center gap-2 ${low() ? "min-w-0 shrink" : "pb-1"}`}>
            <Icon name="circle-alert" class={optional(lack()) ? "tint-blue-ink" : "tint-destructive"} />
            <Text class={`shrink text-sm font-medium ${optional(lack()) ? "text-blue-ink" : "text-destructive"}`}>
              {t(`compose.lacks.${lack()}`, { text: stray(letter) ?? "" })}
            </Text>
          </View>
        )}
      </If>
      <If when={formats()}>
        <View class="-ml-2">
          <Formats blue on={letter} />
        </View>
      </If>
      <SendRow
        answers={isAnswer(letter) ? letter.threadId : null}
        gone={props.gone}
        idle={letter.place() !== "window" && writing(at) !== letter}
        icon={planned() ? "calendar-clock" : undefined}
        label={optional(letter.lacks()) ? t("compose.anyway") : planned()}
        pale={!ready(letter)}
        onSend={(done) => whole(() => send(letter, { at: plan(letter), done }))}
        remindAt={ahead(letter.remindAt())}
        onRemind={askWhen}
        onForget={() => letter.remindAt.set(null)}
        brief={brief()}
      >
        <IconButton
          blue
          icon="type"
          label={t("compose.formats")}
          on={formats()}
          onPress={() => formats.set(!formats())}
        />
        <If
          when={touch}
          else={<IconButton blue icon="paperclip" label={t("compose.attach")} onPress={() => void attach(letter)} />}
        >
          <MenuButton items={() => attachItems(letter)}>
            {(open) => <IconButton blue icon="paperclip" label={t("compose.attach")} on={open()} />}
          </MenuButton>
        </If>
        <If
          when={brief()}
          else={
            <>
              <IconButton
                ref={(view) => (later = view)}
                blue
                icon="calendar-clock"
                label={t("compose.sendLater")}
                onPress={() => askLater(later)}
              />
              <IconButton
                ref={(view) => (remindMe = view)}
                blue
                icon="alarm-clock"
                label={t("act.remind")}
                onPress={() => askWhen(remindMe)}
              />
              <IconButton blue icon="trash-2" label={t("compose.discard")} onPress={() => discard(letter)} />
            </>
          }
        >
          <MenuButton items={rest}>
            {(open) => (
              <IconButton ref={(view) => (more = view)} blue icon="ellipsis" label={t("act.more")} on={open()} />
            )}
          </MenuButton>
        </If>
      </SendRow>
    </View>
  );
}

/** The signature that a letter will have, where it will be. A press on it is for another one, and beside it for the letter. */
function Signature(props: { letter: Letter; onPress: () => void }) {
  const { letter } = props;
  const now = () => signatureOf({ accountId: letter.accountId(), signature: letter.signature() });
  /** What the account has anyway is not picked: if that changes, so does the letter. */
  const pick = (id: string) =>
    letter.signature.set(
      id === (signatureOf({ accountId: letter.accountId(), signature: null })?.id ?? "") ? null : id,
    );
  const items = (): Items => [
    [
      ...signatures().map((one) => ({
        label: titleOf(one),
        checked: one.id === now()?.id,
        onSelect: () => pick(one.id),
      })),
      { label: t("signature.none"), checked: !now(), onSelect: () => pick("") },
    ],
    [{ label: t("signature.change…"), icon: "signature", onSelect: () => openSettings("signatures") }],
  ];
  return (
    <If when={signatures().length && signs({ body: letter.body(), answer: letter.answer })}>
      <View class="cursor-text pt-2" focusable={false} accessible={false} onPress={props.onPress}>
        <MenuButton items={items} class={now()?.html ? "w-full" : "max-w-full self-start"}>
          {() => (
            <View
              role="button"
              accessibilityLabel={aloud(t("signature"), now() ? titleOf(now()!) : t("signature.none"))}
              class={`-mx-2 flex-row gap-1.5 rounded-[8px] px-2 py-1.5 transition-colors duration-120 hover:bg-blue-line active:bg-blue-line ${focus}`}
            >
              <If when={now()} else={<Text class="text-sm text-blue-ink/80">{t("signature.none")}</Text>}>
                {(one) => (
                  <View class={`min-w-0 shrink ${one().html ? "grow" : ""}`}>
                    <Signed by={one()} />
                  </View>
                )}
              </If>
              <Lead class={now() ? "text-base" : "text-sm"}>
                <Icon name="chevron-down" class="size-3.5 tint-blue-ink/70" />
              </Lead>
            </View>
          )}
        </MenuButton>
      </View>
    </If>
  );
}
