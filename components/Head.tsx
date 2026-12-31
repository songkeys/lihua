import { type JSX, signal, Text, untracked, View } from "nsh";
import { t } from "nsh/i18n";
import { OWN } from "../src/faces";
import { account, accountOf, accounts, awaits, caught, folder, glide, Here, leaving, MAIN, strange } from "../src/mail";
import type { Message, Note as Noted, Thread } from "../src/native";
import {
  aloud,
  assistant,
  domainOf,
  fullDate,
  human,
  moment,
  nameOf,
  people,
  senderOf,
  to,
  unbroken,
} from "../src/text";
import { Icon } from "../ui/Icon";
import { Lead } from "../ui/Lead";
import { Tip } from "../ui/Tip";
import { Kind } from "./Composer";
import { Postmark } from "./Postmark";
import { Marked } from "./rows";
import { Paid, Stamp } from "./Stamp";
import { People, Toward, Who } from "./Who";

/** Under its last line there is room for what hangs below it, which would be cut off in the taller typefaces. */
const subjects = "-mb-1.5 pr-20 pb-1.5 text-2xl font-semibold tracking-[-0.016em] text-pretty";

/** How the subject of a letter is set that the user wrote. */
export const ownSubject = `mt-1.5 font-letter text-blue-ink ${subjects}`;

/** How wide a letter's stamp is. */
export const STAMP = "w-[60px]";

/** The top of a letter: who wrote it, or whom the user wrote it to, what about, when, and its stamp. */
export function Head(props: {
  thread: Thread;
  message: Message;
  /** What they do with it, if it is more than a letter: "invites you". */
  does?: string;
  /** What stands at the end of the line under the subject. */
  children?: JSX.Element;
}) {
  const here = Here();
  const thread = () => props.thread;
  const own = () => props.message.outgoing;
  const name = () => senderOf(props.message);
  /** Where it is from, if the name alone says too little: the whole address of a stranger, and the domain of a machine. */
  const from = () => {
    const { address } = props.message.from;
    if (strange(thread())) return address;
    return !human(thread().kind) && name() !== domainOf(address) ? domainOf(address) : null;
  };
  const about = () => {
    const { found, subject } = thread();
    if (props.message.ownSubject) return [props.message.subject];
    return found?.subject.length ? found.subject : [subject || t("draft.untitled")];
  };
  /** Whether everybody it names is there to be seen. That is for one letter, and not for the next in its place. */
  const all = signal(false);
  /** Whether the mark comes down now. */
  const struck = () => leaving().some((one) => one.id === thread().id && one.to === "done");
  const marked = () => struck() || (thread().place === "done" && !here.sent());
  const at = () => (struck() ? Date.now() : (thread().doneAt ?? thread().date));
  /** A title is not set anew under a mark that comes down on it. */
  const clear = untracked(marked);
  const others = () => (
    <Toward
      bare={own()}
      of={props.message}
      open={all()}
      onPress={() => {
        glide();
        all.update((on) => !on);
      }}
    />
  );
  return (
    <View class="min-h-[76px]">
      <If
        when={own()}
        else={
          <View class="flex-row flex-wrap items-center gap-x-2 pr-20">
            <Who is={props.message.from}>
              <Text class="truncate shrink text-base font-semibold text-foreground">{name()}</Text>
            </Who>
            <If when={props.does}>{(does) => <Text class="-ml-1 text-base text-foreground">{does()}</Text>}</If>
            {/* The address and the arrow go to the next line together. */}
            <View class={`max-w-full shrink flex-row items-center gap-x-1 ${from() ? "" : "-ml-1.5"}`}>
              <If when={from()}>
                {(from) => (
                  // It gives way first, and at its beginning: whose address it is stands at its end.
                  <Text
                    class={`min-w-0 shrink-[1000] select-text text-sm ${strange(thread()) ? "text-foreground" : "text-muted-foreground"}`}
                    style={{ numberOfLines: 1, textOverflow: "ellipsis-start" }}
                  >
                    {from()}
                  </Text>
                )}
              </If>
              <View class={`min-w-0 shrink ${from() ? "max-w-[65%]" : ""}`}>{others()}</View>
            </View>
          </View>
        }
      >
        <View class="flex-row flex-wrap items-center gap-x-1 pr-20">
          <Kind icon="send">{to(people([...props.message.to, ...props.message.cc].map(nameOf)))}</Kind>
          {others()}
        </View>
      </If>
      <If when={all()}>
        <People of={props.message} class="mt-1.5 mb-2 pr-20" />
      </If>
      <Text
        role="header"
        maxFontSizeMultiplier={1.5}
        class={`select-text ${clear ? "pr-28" : ""} ${own() ? ownSubject : `mt-1.5 ${subjects} text-foreground ${human(thread().kind) ? "font-letter" : ""}`}`}
      >
        <Marked of={about()} />
      </Text>
      <Place blue={own()} of={thread()} at={props.message.date}>
        {props.children}
      </Place>
      {/* The mark lies on the stamp and on the paper beside it, in the ink that each needs. */}
      <View class="pointer-events-none absolute top-0 -right-2">
        <If when={marked()}>
          <Postmark at={at()} fresh={struck()} class={MARK} />
        </If>
        <If
          when={own() || human(thread().kind)}
          else={
            <Paid of={thread().address} name={name()} doubtful={caught(thread())} class="top-0 right-0 size-[58px]" />
          }
        >
          <If when={own()} else={<Stamp of={thread().address} name={name()} doubtful={caught(thread())} class={ON} />}>
            <Stamp of={OWN} class={ON} />
          </If>
          <If when={marked()}>
            <View class={`absolute top-0 right-0 aspect-[128/156] overflow-hidden ${STAMP}`}>
              <Postmark at={at()} fresh={struck()} onStamp class={MARK} />
            </View>
          </If>
        </If>
      </View>
    </View>
  );
}

/**
 * Under the subject, as small print: when a letter came, and where it lies, as far as that is not what the user looks at
 * already.
 */
function Place(props: { of: Thread; at: number; blue?: boolean; children?: JSX.Element }) {
  /** Beside a list that has only one mailbox or folder, nobody needs to be told which. */
  const listed = Here() === MAIN;
  const ink = () => `min-w-0 shrink truncate text-sm ${props.blue ? "text-blue-ink/85" : "text-muted-foreground"}`;
  const mailbox = () => (accounts().length > 1 && !(listed && account()) ? accountOf(props.of.accountId) : undefined);
  /** The stamp of a person comes down as far as this line, and the round one of a machine does not. */
  const beside = () => props.blue || human(props.of.kind);
  return (
    <View class={`mt-1 flex-row flex-wrap items-center gap-x-3.5 gap-y-1.5 ${beside() ? "pr-20" : ""}`}>
      <Text class={ink()} tooltip={<Tip label={fullDate(props.at)} />}>
        {moment(props.at)}
      </Text>
      <If when={mailbox()}>
        {(mailbox) => (
          <View class="max-w-full flex-row items-center gap-x-1.5">
            <View class={`size-1.5 rounded-full bg-account-${mailbox().color + 1}`} />
            <Text class={ink()}>{mailbox().label}</Text>
          </View>
        )}
      </If>
      <Each of={props.of.folders.filter((name) => !listed || name !== folder())}>
        {(name) => (
          <View class="max-w-full flex-row items-center gap-x-1.5">
            <Icon name="folder" class={`size-3.5 ${props.blue ? "tint-blue-ink/85" : ""}`} />
            <Text class={ink()}>{name()}</Text>
          </View>
        )}
      </Each>
      <If when={props.of.laterUntil}>
        {(until) => (
          <View class="max-w-full flex-row items-center gap-x-1.5">
            <Icon name="alarm-clock" class="size-3.5 tint-primary" />
            <Text class="min-w-0 shrink text-sm text-primary">
              {t(awaits(props.of) ? "remind.back" : "later.back", { time: moment(until(), true) })}
            </Text>
          </View>
        )}
      </If>
      {props.children}
    </View>
  );
}

const ON = `absolute top-0 right-0 rotate-3 ${STAMP}`;
/** Where the postmark is, seen from the stamp. */
const MARK = "absolute -top-1.5 right-[44px] w-[66px]";

/**
 * What somebody noted down about a letter: a slip of the blue paper that everything of this side is written on.
 * Who it was and when stay in one line.
 */
export const Note = (props: { note: Noted; class?: string }) => (
  <View class="mt-4 max-w-full flex-row gap-2 self-start rounded-[6px] bg-blue px-3 py-2 ring-1 ring-blue-line">
    <If when={props.note.agent}>
      <Lead class="text-sm">
        <Icon name="bot" class="tint-blue-ink" />
      </Lead>
    </If>
    <Text class={`min-w-0 shrink text-pretty text-sm text-blue-ink ${props.class ?? ""}`}>
      {props.note.text}
      <Text class="text-xs text-blue-ink/80">
        {`　${unbroken(
          aloud(
            props.note.agent && t("note.by", { agent: assistant(props.note.agent) }),
            moment(props.note.at, props.note.agent !== null),
          ),
        )}`}
      </Text>
    </Text>
  </View>
);
