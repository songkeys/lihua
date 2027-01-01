import {
  batch,
  createMotion,
  effect,
  type JSX,
  type KeyEvent,
  keymap,
  PanResponder,
  signal,
  Text,
  untracked,
  View,
} from "nsh";
import { TextView } from "nsh/base";
import { t } from "nsh/i18n";
import { desk, small } from "../src/desk";
import { asides } from "../src/find";
import {
  advised,
  ahead,
  answer,
  answered,
  asked,
  beside,
  close,
  decline,
  edit,
  foldUp,
  foremost,
  forward,
  heard,
  type Letter,
  newcomers,
  onDesk,
  plain,
  post,
  respond,
  rewrite,
  sending,
  sendNow,
  sentOff,
  settleFor,
  standing,
  takeOut,
  throwOut,
  toAnswer,
  unsent,
  why,
  writeOwn,
  writing,
  written,
} from "../src/letters";
import {
  block,
  Here,
  type Leaving,
  leaving,
  MAIN,
  type Open,
  page,
  strange,
  stuck,
  turned,
  welcome,
} from "../src/mail";
import { type Answer as Answers, type Draft, engine, type Thread } from "../src/native";
import { attached } from "../src/placed";
import { letterKeys } from "../src/prefs";
import { keyOf } from "../src/shortcuts";
import { assistant, face, listed, moment, nameOf, senderOf, spaced, to } from "../src/text";
import { Button, IconButton } from "../ui/Button";
import { focus } from "../ui/focus";
import { Field } from "../ui/Form";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { Lead } from "../ui/Lead";
import { Tip } from "../ui/Tip";
import { touch } from "../ui/touch";
import { BLANK, capsule, Composer, Crown, Kind, LAIN, Page, Reminder, Sender, SendRow, Signature } from "./Composer";
import { ownSubject } from "./Head";
import { DraftFiles } from "./LetterFiles";
import { Comes } from "./Invitation";
import { lettering } from "./MessageView";
import { Placed } from "./Placed";
import { unfold } from "./motion";
import { lying as shadow, paper, serif } from "./Paper";
import { alone, leaveEdge, type Lying, moveEdge, overButtons, resetEdge, share, sliding, want } from "./pile";
import { begins } from "./rows";

/**
 * The blue sheet under a letter. It lies there as a line that says what can be written on it, or what is written there
 * already, and opens up for the whole of that. What goes out by itself is torn off along its holes.
 */
export function Slip(props: { one: Lying }) {
  const at = Here();
  const one = () => props.one;
  const [id, key] = untracked(() => [one().open!.thread.id, one().key]);
  const now = () => share(at, one());
  /** It goes by itself, with what was written on it. */
  const off = () => (one().leaves?.sheet === key ? one().leaves : undefined);
  const letter = () => (off() ? off()!.letter : beside(id, at));
  const draft = () => (off() ? off()!.draft : written(id)[0]);
  const waits = () => written(id).some(({ id, state }) => state === "waiting" && id !== letter()?.kept()?.id);
  const close = () => foldUp(at);
  return (
    <View
      ref={sliding(at, () => [now().white, now().blue])}
      class={`absolute rounded-b-[8px] ${paper.blue}`}
      style={{
        top: at.desk().top + now().white,
        left: at.desk().letter.left,
        width: at.desk().letter.width,
        height: now().blue,
        boxShadow: off() ? shadow() : undefined,
      }}
    >
      <View ref={sliding(at, () => now().blue)} class="absolute inset-0 overflow-hidden rounded-b-[8px]">
        <If
          when={one().out}
          else={
            <If when={one().sheet}>
              <Folded open={one().open!} />
            </If>
          }
        >
          <Unfolded height={now().blue}>
            <Each of={letter() ? [letter()!] : []}>
              {(letter) => (
                <Composer
                  letter={letter()}
                  crown={letter().kind() === "reply" && waits() ? <Choice own /> : undefined}
                  onClose={close}
                  leaves={off()}
                />
              )}
            </Each>
            <If when={letter() ? null : draft()}>
              {(draft) => (
                <Written
                  draft={draft()}
                  beside
                  onClose={close}
                  onHeight={(height) => want(at, key, height)}
                  leaves={off()}
                />
              )}
            </If>
          </Unfolded>
        </If>
      </View>
      <Holes seen={one().sheet !== undefined} />
      <If when={!small() && one().out && !one().leaves}>
        <Edge at={now().white} />
      </If>
    </View>
  );
}

/** Where it can be torn off: the desk is seen through them. */
export const Holes = (props: { seen: boolean }) => (
  <View
    class={`pointer-events-none absolute inset-x-1.5 -top-0.5 border-t-4 border-dotted border-desk transition-opacity duration-180 ${props.seen ? "" : "opacity-0"}`}
  />
);

/** The edge between a letter and what is written to it, to be moved: whichever needs more room takes it from the other. */
function Edge(props: { at: number }) {
  const at = Here();
  let from = 0;
  const { panHandlers } = PanResponder.create({
    onStartShouldSetPanResponder: () => true,
    onPanResponderGrant: () => void (from = props.at),
    // A press that moves nothing is none of that.
    onPanResponderMove: (_, { dy }) => void (dy && moveEdge(at, from + dy)),
    onPanResponderRelease: leaveEdge,
    onPanResponderTerminate: leaveEdge,
  });
  const step = ({ key }: KeyEvent) => {
    const by = key === "ArrowUp" ? -24 : key === "ArrowDown" ? 24 : 0;
    if (by) batch(() => (moveEdge(at, props.at + by), leaveEdge()));
  };
  return (
    <View
      {...panHandlers}
      role="splitter"
      accessibilityLabel={t("answer.edge")}
      onPress={(e) => e.clickCount === 2 && resetEdge()}
      onKeyDown={step}
      // A finger needs more of it, and only at the middle, clear of what else there is to press.
      class={`group absolute cursor-ns-resize items-center rounded-[4px] ${touch ? "-top-6 h-10 w-32 self-center pt-6" : "inset-x-0 -top-1.5 h-4 pt-1.5"} ${focus}`}
    >
      <View class="mt-[5px] h-1 w-9 rounded-full bg-blue-ink/20 transition-colors duration-120 group-hover:bg-blue-ink/45 group-active:bg-blue-ink/60" />
    </View>
  );
}

/** All of the sheet is there from the start, and comes into view as it opens. */
function Unfolded(props: { height: number; children: JSX.Element }) {
  const { opacity } = createMotion({ enter: "fadeIn", duration: 200 });
  return (
    <View class="absolute inset-x-0 top-0" style={{ height: props.height, opacity }}>
      {props.children}
    </View>
  );
}

/** What one sees of it as long as the letter is only read. */
export function Folded(props: { open: Open }) {
  const at = Here();
  const thread = () => props.open.thread;
  const draft = () => foremost(thread().id);
  const is = (begun: boolean) => (draft() && (draft()!.state === "editing") === begun ? draft() : undefined);
  /** That of a meeting is asked first, unless something else waits there for the user's word. */
  const meets = () => (!is(false) || advised(props.open) ? asked(props.open) : null);
  const letter = () => toAnswer(props.open) ?? props.open.main;
  const many = () => letter().to.length + letter().cc.length > 1;
  return (
    <If
      when={!strange(thread()) && !meets()}
      else={
        <If when={meets()} else={<Question thread={thread()} />}>
          {(open) => <Coming open={open()} />}
        </If>
      }
    >
      <If
        when={is(false)}
        else={
          <If
            when={is(true)}
            else={
              <Line
                icon="reply"
                says={spaced(t("answer.invite", { name: senderOf(letter()) }))}
                shortcut="reply"
                onPress={() => answer(at, false)}
              >
                <If when={many()}>
                  <Button
                    kind="clear"
                    icon="reply-all"
                    label={t("act.replyAll")}
                    shortcut={keyOf("replyAll")}
                    folds
                    onPress={() => answer(at, true)}
                    class="min-h-8 px-3"
                  />
                </If>
                <Button
                  kind="clear"
                  icon="forward"
                  label={t("act.forward.word")}
                  shortcut={keyOf("forward")}
                  folds
                  onPress={() => void forward(at)}
                  class="min-h-8 px-3"
                />
              </Line>
            }
          >
            {(draft) => (
              <Line icon="file-pen" label={t("draft")} says={begins(draft())} onPress={() => answer(at, false)}>
                <Button kind="clear" label={t("draft.goOn")} onPress={() => answer(at, false)} class="min-h-8 px-3" />
              </Line>
            )}
          </If>
        }
      >
        {(draft) => (
          <Line
            icon={standing(draft()).icon}
            bad={standing(draft()).bad}
            label={draft().state === "waiting" ? t("answer.waits") : standing(draft()).text}
            below={begins(draft())}
            onPress={() => takeOut(at)}
          >
            {/* Where there is less room that is only where the draft is looked at. */}
            <If when={draft().state === "waiting" && at.desk().letter.width > 520}>
              <Button kind="clear" label={t("draft.own")} onPress={() => writeOwn(at)} class="min-h-8 px-3" />
            </If>
            <Button
              kind="primary"
              label={t(draft().state === "waiting" ? "draft.look" : "look")}
              onPress={() => takeOut(at)}
              class="min-h-8 px-4"
            />
          </Line>
        )}
      </If>
    </If>
  );
}

/** A line on the blue sheet that opens it, wherever one presses on it, and what else there is to press at its end. */
function Line(props: {
  icon: IconName;
  bad?: boolean;
  /** What lies there, and the first words of it, or what is asked for in their place. */
  label?: string;
  says?: string;
  below?: string;
  shortcut?: "reply";
  onPress: () => void;
  children: JSX.Element;
}) {
  const at = Here();
  /** The icon hangs in the margin, for which that of a letter on a phone has no room. */
  const margin = () => (small() ? 40 : at.desk().letter.margin);
  /** There the strip may be as high as what it says. */
  const whole = () => (small() ? "text-pretty" : "truncate");
  return (
    <View
      class={`@container flex-1 flex-row items-center gap-1 transition-colors duration-120 hover:bg-blue-line/50 ${small() ? "py-1.5" : ""}`}
      style={{ paddingRight: Math.max(10, margin() - 14) }}
      // What it does has a name and a stop for the keys inside.
      focusable={false}
      accessible={false}
      onPress={props.onPress}
    >
      <View
        role="button"
        accessibilityLabel={[props.label, props.says ?? props.below].filter(Boolean).join(", ")}
        tooltip={props.shortcut && <Tip label={t("act.reply")} shortcut={keyOf(props.shortcut)} />}
        onPress={props.onPress}
        class={`min-w-0 flex-1 rounded-[6px] py-1 ${focus}`}
        style={{ marginLeft: margin() }}
      >
        <Before icon={props.icon} bad={props.bad} />
        <View class="flex-row items-baseline gap-2">
          <If when={props.label}>
            <Text
              class={`text-sm font-medium ${props.says ? "shrink-0" : `min-w-0 shrink ${whole()}`} ${props.bad ? "text-destructive" : "text-blue-ink"}`}
            >
              {props.label}
            </Text>
          </If>
          <If when={props.says}>
            <Text class={`min-w-0 shrink truncate ${serif} text-base text-blue-ink/85`}>{props.says}</Text>
          </If>
        </View>
        <If when={props.below}>
          <Text class={`mt-0.5 truncate ${serif} text-base text-blue-ink/85`}>{props.below}</Text>
        </If>
      </View>
      {props.children}
    </View>
  );
}

/** In the margin of the strip, before its words. On a phone these may take many lines. */
const Before = (props: { icon: IconName; bad?: boolean }) => (
  <View class={`pointer-events-none absolute -left-[27px] ${small() ? "top-0" : "inset-y-0 justify-center"}`}>
    <Lead class={`${serif} text-base`}>
      <Icon name={props.icon} class={`size-4 ${props.bad ? "tint-destructive" : "tint-blue-ink/80"}`} />
    </Lead>
  </View>
);

/**
 * The card that comes with an invitation, to tick whether the user will be there. It stays there with what they ticked, and
 * they may tick something else at any time.
 */
function Coming(props: { open: Open }) {
  const at = Here();
  const now = () => props.open.main.meeting!.answer;
  const advice = () => (now() ? undefined : advised(props.open));
  const says = () => {
    const by = advice();
    if (by) return t(`meeting.advice.${by.answer!}`, { agent: assistant(by.agent) });
    return t(now() ? `meeting.${heard(props.open)}` : "meeting.question");
  };
  const begun = () => unsent(props.open.thread.id);
  const over = () => small() || overButtons(at, props.open);
  const margin = () => at.desk().letter.margin;
  return (
    <View
      class={`flex-1 ${over() ? "justify-center" : "flex-row items-center gap-1"} ${small() ? "gap-3 px-3 py-3" : "gap-2"}`}
      style={small() ? undefined : { paddingLeft: margin(), paddingRight: Math.max(10, margin() - 14) }}
    >
      <View class={small() ? "ml-7" : over() ? "" : "min-w-0 flex-1"}>
        <Before icon={advice() ? "bot" : now() ? "check" : "calendar"} />
        <Text class={`truncate ${serif} text-base text-blue-ink`}>{spaced(says())}</Text>
        <If when={advice()?.reason}>
          {(reason) => (
            <Text class={`mt-0.5 text-sm text-blue-ink/85 ${touch ? "text-pretty" : "truncate"}`}>{reason()}</Text>
          )}
        </If>
      </View>
      <View class="flex-row items-center gap-1">
        <View
          role="group"
          accessibilityLabel={t("meeting.question")}
          class={`flex-row ${capsule} ${small() ? "flex-1" : ""}`}
        >
          <Each of={["accepted", "tentative", "declined"] as const} key={(one) => one}>
            {(one) => <Box answer={one()} ticked={now() === one()} advised={advice()?.answer === one()} />}
          </Each>
        </View>
        {/* On phones and tablets that is at the foot of the screen. */}
        <If when={!touch}>
          <View class="mx-1 h-4 w-px bg-blue-ink/20" />
          <If
            when={begun()}
            else={
              <IconButton
                blue
                icon="reply"
                label={t("act.reply")}
                shortcut={keyOf("reply")}
                onPress={() => answer(at, false)}
              />
            }
          >
            <Button
              kind="clear"
              icon="file-pen"
              label={t("draft")}
              onPress={() => answer(at, false)}
              class="min-h-8 px-3"
            />
          </If>
        </If>
      </View>
    </View>
  );
}

const keys: Partial<Record<Answers, "welcome" | "block">> = { accepted: "welcome", declined: "block" };

/** One of the boxes on that card. What stands in it takes the same room as an empty one, so that nothing moves. */
function Box(props: { answer: Answers; ticked: boolean; advised: boolean }) {
  const at = Here();
  const label = () => t(`meeting.${props.answer}`);
  const key = () => (keys[props.answer] && letterKeys() ? keyOf(keys[props.answer]!) : undefined);
  return (
    <View
      role="button"
      accessibilityLabel={label()}
      accessibilityState={{ selected: props.ticked }}
      tooltip={key() && <Tip label={label()} shortcut={key()} />}
      onPress={() => respond(at, props.answer)}
      class={`${part(props.ticked)} ${small() ? "flex-1 justify-center" : ""}`}
    >
      <If
        when={props.ticked}
        else={
          <If when={props.advised} else={<View class="size-3.5 rounded-full border-[1.5px] border-blue-ink/40" />}>
            <Icon name="bot" class="size-3.5 tint-blue-ink" />
          </If>
        }
      >
        <Comes answer={props.answer} />
      </If>
      <Text class={`text-small font-medium ${props.ticked ? "text-blue-ink" : "text-blue-ink/85"}`}>{label()}</Text>
    </View>
  );
}

/** Whoever writes for the first time is let in or not, before anything else is said to them. */
function Question(props: { thread: Thread }) {
  const at = Here();
  const them = () => [props.thread];
  const name = () => face(props.thread);
  return (
    <View
      class={`flex-1 justify-center gap-0.5 ${small() ? "py-4" : ""}`}
      style={{ paddingHorizontal: at.desk().letter.margin }}
    >
      <Text role="header" class="truncate text-base font-semibold text-blue-ink">
        {spaced(t("screener.ask", { name: name() }))}
      </Text>
      <Text class="text-pretty text-sm text-blue-ink/85">{t("screener.note")}</Text>
      <View class="mt-2 -mb-0.5 flex-row gap-1.5">
        <Button
          kind="primary"
          icon="user-round-check"
          label={t("screener.welcome")}
          shortcut={keyOf("welcome")}
          onPress={() => welcome(them())}
        />
        <Button
          kind="clear"
          icon="ban"
          label={t("screener.block")}
          shortcut={keyOf("block")}
          onPress={() => block(them())}
        />
      </View>
    </View>
  );
}

/** One of several to pick from on the blue sheet. */
const part = (on: boolean) =>
  `${touch ? "min-h-9" : "min-h-7"} flex-row items-center gap-1.5 rounded-full px-3 transition-colors duration-120 ${focus} ${on ? "bg-glass-press shadow-xs" : "hover:bg-blue-line active:bg-blue-line"}`;

/** What an assistant wrote lies there beside a sheet of the user's own, and neither gets in the way of the other. */
export function Choice(props: { own?: boolean }) {
  const at = Here();
  return (
    <View role="tablist" class={`flex-row ${capsule}`}>
      <Pick icon="bot" label={t("draft.theirs")} on={!props.own} onPress={() => takeOut(at)} />
      <Pick icon="square-pen" label={t("draft.own")} on={props.own ?? false} onPress={() => answer(at, false)} />
    </View>
  );
}

const Pick = (props: { icon: IconName; label: string; on: boolean; onPress: () => void }) => (
  <View
    role="tab"
    accessibilityLabel={props.label}
    accessibilityState={{ selected: props.on }}
    onPress={() => !props.on && props.onPress()}
    class={part(props.on)}
  >
    <Icon name={props.icon} class={`size-3.5 ${props.on ? "tint-blue-ink" : "tint-blue-ink/75"}`} />
    <Text class={`text-small font-medium ${props.on ? "text-blue-ink" : "text-blue-ink/85"}`}>{props.label}</Text>
  </View>
);

/** Puts away what lies on the desk by itself: whoever turns to something else is done with it for now. */
export function untilElse(putAway: () => void) {
  const at = untracked(() => [page(), turned()].join());
  effect(() => void ([page(), turned()].join() !== at && untracked(putAway)));
}

/** The letter that is written by itself, over whatever else is open. */
export function Fresh(props: { letter: Letter }) {
  const { letter } = props;
  const leaves = () => leaving().find((one) => one.letter === letter);
  untilElse(() => onDesk() === letter && close(letter));
  const width = () => Math.min(860, desk().room.width);
  return (
    <View
      sharedElement={letter.kept() ? `letter ${letter.kept()!.id}` : BLANK}
      sharedTransition={unfold}
      sharedResize="clip"
      class={`absolute rounded-[8px] ${paper.blue}`}
      style={{
        top: desk().top,
        left: desk().room.left + (desk().room.width - width()) / 2,
        width: width(),
        height: desk().room.height,
        boxShadow: shadow(),
      }}
    >
      <Composer
        letter={letter}
        margin={Math.round(Math.max(36, Math.min((width() - 660) / 2, 100)))}
        onClose={() => close(letter)}
        leaves={leaves()}
      />
    </View>
  );
}

/** A letter that goes out and answers nothing that is open. */
export function Lone(props: { draft: Draft; leaves?: Leaving }) {
  const id = untracked(() => props.draft.id);
  return (
    <View
      ref={sliding(MAIN, () => alone(id))}
      sharedElement={`letter ${id}`}
      sharedTransition={unfold}
      sharedResize="clip"
      class={`absolute rounded-[8px] ${paper.blue}`}
      style={{
        top: desk().top,
        left: desk().letter.left,
        width: desk().letter.width,
        height: alone(id),
        boxShadow: shadow(),
      }}
    >
      <Written draft={props.draft} onHeight={(height) => want(MAIN, id, height)} leaves={props.leaves} />
    </View>
  );
}

type Reads = {
  draft: Draft;
  /** Whether it lies under the letter it answers. */
  beside?: boolean;
  onClose?: () => void;
  onHeight: (height: number) => void;
  leaves?: Leaving;
};

/**
 * A letter that is written: an agent's that waits for the user's word, or the user's own that is not there yet. With
 * whatever is changed in it, it lies there anew, so that nobody says yes to what they have not seen.
 */
export const Written = (props: Reads) => (
  <Each of={[props.draft]} key={(draft) => draft.version}>
    {(draft) => (
      <Version
        draft={draft()}
        beside={props.beside}
        onClose={props.onClose}
        onHeight={props.onHeight}
        leaves={props.leaves}
      />
    )}
  </Each>
);

function Version(props: Reads) {
  const draft = () => props.draft;
  const said = () => standing(draft());
  const waits = () => draft().state === "waiting";
  const everyone = () => [...draft().to, ...draft().cc, ...draft().bcc];
  /** An answer goes to those on the letter, and has its subject. Whatever is otherwise has to be seen. */
  const letter = untracked(() => (draft().kind === "reply" ? answered(draft()) : undefined));
  const usual = {
    people: untracked(() => everyone().length === draft().to.length && !newcomers(draft().to, letter).length),
    subject: untracked(() => letter && engine.reply(letter.id, false).subject === draft().subject),
  };
  const { agent, reason, feedback } = untracked(draft);
  const by = assistant(agent);
  /** What the agent remarked, or what it was told about it. By itself, the first line says who wrote it. */
  const remark = () => {
    if (draft().state === "declined") return feedback && t("draft.asked", { words: feedback });
    if (!waits()) return null;
    return reason ? t("draft.says", { agent: by, reason }) : props.beside && t("draft.by", { agent: by });
  };
  /** What the user only began goes on where they press on it. */
  const goOn = () => (draft().state === "editing" ? () => edit(draft()) : undefined);
  return (
    <Page
      reads
      onHeight={props.onHeight}
      onRest={goOn()}
      stamped={!props.beside}
      paid={props.leaves?.paid || (sentOff(draft()) && !stuck(draft()))}
      gone={props.leaves !== undefined}
      crown={
        <Crown onClose={props.onClose}>
          <If
            when={waits() && props.beside}
            else={
              <Kind icon={said().icon} bad={said().bad}>
                {said().text}
              </Kind>
            }
          >
            <Choice />
          </If>
        </Crown>
      }
      under={<DraftFiles files={attached(draft())} />}
      foot={
        <If when={waits()} else={<Own draft={draft()} />}>
          <Ready draft={draft()} gone={props.leaves !== undefined} />
        </If>
      }
    >
      <If when={!props.beside}>
        <Text role="header" class={`select-text ${ownSubject}`}>
          {draft().subject || t("draft.untitled")}
        </Text>
      </If>
      <If when={props.beside && !usual.subject}>
        <Text class="mt-1 text-sm text-blue-ink select-text">{draft().subject}</Text>
      </If>
      {/* What the user says yes to is all here: everybody it goes to, and by address who is not on the letter. */}
      <If
        when={props.beside && usual.people}
        else={
          <>
            <Everyone draft={draft()} />
            <Sender accountId={draft().accountId} from={draft().from} />
          </>
        }
      >
        <View class="max-w-full flex-row flex-wrap items-center gap-x-3">
          <Text class="min-w-0 shrink text-sm font-semibold text-blue-ink select-text">
            {to(listed(everyone().map(nameOf)))}
          </Text>
          <Sender accountId={draft().accountId} from={draft().from} />
        </View>
      </If>
      <If when={remark()}>{(words) => <Remark>{words()}</Remark>}</If>
      <If when={stuck(draft())}>
        <Why draft={draft()} />
      </If>
      <View
        class={`mt-3.5 ${goOn() ? "cursor-text" : ""} ${draft().state === "declined" ? "opacity-75" : ""}`}
        focusable={false}
        accessible={false}
        onPress={goOn()}
      >
        {/* As it goes out, to the letter. */}
        <TextView
          html={engine.written(draft().body)}
          extensions={asides}
          classes={lettering.mine}
          selectable={!goOn()}
          renderImage={({ src, alt, width }) => (
            <Placed
              file={draft().files.find(({ id }) => src === `cid:${id}`)}
              name={alt ?? ""}
              width={Number(width) || null}
            />
          )}
        />
      </View>
      <Signature of={draft().accountId} under={draft().body} onPress={goOn()} />
    </Page>
  );
}

/** What an assistant and the user say to each other about a letter. It lies apart, for nobody to take it for the letter's. */
const Remark = (props: { children: JSX.Element }) => (
  <View class="mt-2 max-w-full flex-row gap-2 self-start rounded-[6px] bg-blue-ink/[0.08] px-2.5 py-1.5">
    <Lead class="text-small">
      <Icon name="bot" class="size-3.5 tint-blue-ink" />
    </Lead>
    <Text class="min-w-0 shrink text-pretty text-small text-blue-ink select-text">{props.children}</Text>
  </View>
);

/** Everyone it goes to, by name and address. */
function Everyone(props: { draft: Draft }) {
  const rows = () => (["to", "cc", "bcc"] as const).filter((how) => props.draft[how].length > 0);
  return (
    <View class="mt-1 gap-0.5 pr-20">
      <Each of={rows()} key={(how) => how}>
        {(how) => (
          <Text class="text-sm text-blue-ink/85 select-text">
            {`${t(`compose.${how()}`)}　${listed(props.draft[how()].map(({ name, address }) => (name ? `${name} <${address}>` : address)))}`}
          </Text>
        )}
      </Each>
    </View>
  );
}

/** Why it did not get through. */
function Why(props: { draft: Draft }) {
  const error = () => props.draft.error;
  return (
    <View class="mt-3 items-start gap-1">
      <Each of={why(props.draft)}>{(words) => <Text class="text-sm text-blue-ink select-text">{words()}</Text>}</Each>
      <If when={error() && !plain(error()!) ? error()!.said || error()!.text : null}>
        {(said) => <Said of={said()} />}
      </If>
    </View>
  );
}

/** What a server said, for whoever can read it. */
export function Said(props: { of: string }) {
  const open = signal(false);
  return (
    <If
      when={open()}
      else={
        <View
          role="button"
          accessibilityLabel={t("draft.details")}
          onPress={() => open.set(true)}
          class={`self-start rounded-[6px] ${focus}`}
        >
          <Text class="text-sm font-medium text-primary">{t("draft.details")}</Text>
        </View>
      }
    >
      <Text class="text-sm text-blue-ink/85 select-text">{props.of}</Text>
    </If>
  );
}

/** What the user began to say to an agent about its letters, by their ids. */
const wishes = new Map<string, string>();

/** What the user can say to a letter an agent wrote. Nothing goes out without it. */
function Ready(props: { draft: Draft; gone: boolean }) {
  const at = Here();
  const draft = () => props.draft;
  const again = signal(untracked(() => wishes.has(draft().id)));
  const since = Date.now();
  /** The agent may have asked for a time that is still to come. */
  const later = () => ahead(draft().sendAt);
  return (
    <If when={!again()} else={<Again draft={draft()} onClose={() => again.set(false)} />}>
      <SendRow
        answers={draft().kind === "reply" ? draft().threadId : null}
        icon={later() ? "calendar-clock" : undefined}
        label={later() ? t("later.send.take", { time: moment(later()!, true) }) : undefined}
        idle={writing(at) !== null}
        remindAt={ahead(draft().remindAt)}
        onSend={(done) => post(draft(), { done })}
        gone={props.gone}
      >
        <Button kind="clear" label={t("draft.edit")} onPress={() => edit(draft())} class="px-3" />
        <Button kind="clear" label={t("draft.again…")} onPress={() => again.set(true)} class="px-3" />
        <IconButton
          blue
          icon="trash-2"
          label={t("draft.decline")}
          onPress={() => Date.now() - since > LAIN && decline(draft())}
        />
      </SendRow>
    </If>
  );
}

/** Has the agent write it again, with a word on what to change if the user has one. */
function Again(props: { draft: Draft; onClose: () => void }) {
  const { id, agent } = props.draft;
  const words = signal(wishes.get(id) ?? "");
  // What is begun is still there for whoever looks something up first.
  effect(() => void (words() ? wishes.set(id, words()) : wishes.delete(id)));
  const ask = () => t("draft.why", { agent: assistant(agent) });
  const go = () => rewrite(props.draft, words()) && wishes.delete(id);
  const cancel = () => {
    props.onClose();
    wishes.delete(id);
  };
  // Here the keys that send a letter must not send this one.
  keymap.bind({ "mod+enter": go, "mod+shift+enter": go, escape: cancel }, { when: "always", overFocused: true });
  return (
    <View class="gap-3">
      <Field autoFocus large label={ask()} placeholder={ask()} value={words()} onChange={words.set} onSubmit={go} />
      <View class="flex-row-reverse flex-wrap gap-1">
        <Button kind="primary" icon="refresh-cw" label={t("draft.rewrite")} onPress={go} class="ml-1" />
        <Button kind="clear" label={t("cancel")} onPress={cancel} />
      </View>
    </View>
  );
}

/** What can still be done about the user's own letter, or about one that is written again. */
function Own(props: { draft: Draft }) {
  const draft = () => props.draft;
  const is = (...states: Draft["state"][]) => states.includes(draft().state) && !sending(draft());
  return (
    <View class="min-h-9 flex-row-reverse flex-wrap items-center gap-1.5">
      <If when={is("editing")}>
        <Button
          kind="primary"
          icon="square-pen"
          label={t("draft.goOn")}
          shortcut={keyOf("reply")}
          onPress={() => edit(draft())}
        />
      </If>
      <If when={stuck(draft())}>
        <Button kind="primary" icon="send" label={t("draft.again")} onPress={() => post(draft())} />
      </If>
      <If when={is("queued")}>
        <Button kind="primary" icon="send" label={t("draft.now")} onPress={() => sendNow(draft())} />
      </If>
      <If when={is("declined")}>
        <Button kind="primary" icon="check" label={t("draft.settle")} onPress={() => settleFor(draft())} />
      </If>
      <If when={ahead(draft().remindAt)}>{(at) => <Reminder at={at()} />}</If>
      <View class="mr-auto -ml-2 flex-row items-center">
        <If when={is("queued", "failed", "declined")}>
          <Button kind="clear" label={t("draft.edit")} onPress={() => edit(draft())} class="px-3" />
        </If>
        <If when={is("editing", "queued", "failed", "unsure")}>
          <IconButton blue icon="trash-2" label={t("compose.discard")} onPress={() => throwOut(draft())} />
        </If>
      </View>
    </View>
  );
}
