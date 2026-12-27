import { signal, Text, untracked, View } from "nsh";
import { t } from "nsh/i18n";
import { accountOf, accounts, caught, glide, leaving, strange } from "../src/mail";
import type { Message, Note as Noted, Thread } from "../src/native";
import { aloud, assistant, domainOf, fullDate, human, moment, unbroken } from "../src/text";
import { Icon } from "../ui/Icon";
import { Lead } from "../ui/Lead";
import { roomForDots } from "../ui/line";
import { Tip } from "../ui/Tip";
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

/** The top of a letter: who wrote it, when, what about, and its stamp. */
export function Head(props: {
  thread: Thread;
  message: Message;
  name: string;
  at: number;
  /** What they do with it, if it is more than a letter: "invites you". */
  does?: string;
}) {
  const thread = () => props.thread;
  /** Written out where the name alone says too little: all of it for a stranger, and for a machine where it is from. */
  const address = () => props.message.from.address;
  const domain = () => domainOf(address());
  /** Whether everybody it names is there to be seen. That is for one letter, and not for the next in its place. */
  const all = signal(false);
  /** Whether the mark comes down now. */
  const struck = () => leaving().some((one) => one.id === thread().id && one.to === "done");
  const marked = () => struck() || thread().place === "done";
  const at = () => (struck() ? Date.now() : (thread().doneAt ?? thread().date));
  /** A title is not set anew under a mark that comes down on it. */
  const clear = untracked(marked);
  return (
    <View class="min-h-[76px]">
      <View class="flex-row flex-wrap items-center gap-x-2 pr-20">
        <Who is={props.message.from}>
          <Text class="truncate shrink text-base font-semibold text-foreground">{props.name}</Text>
        </Who>
        <If when={props.does}>{(does) => <Text class="text-base text-foreground">{does()}</Text>}</If>
        <Toward
          of={props.message}
          open={all()}
          onPress={() => {
            glide();
            all.update((on) => !on);
          }}
        />
        <If when={!human(thread().kind) && !strange(thread()) && props.name !== domain()}>
          <Text class="min-w-0 shrink truncate text-sm text-muted-foreground">{domain()}</Text>
        </If>
        <If when={accounts().length > 1}>
          <View class="max-w-full flex-row items-center gap-x-1.5">
            <View class={`size-1.5 rounded-full bg-account-${(accountOf(thread().accountId)?.color ?? 0) + 1}`} />
            <Text class="min-w-0 shrink truncate text-sm text-muted-foreground">
              {accountOf(thread().accountId)?.label}
            </Text>
          </View>
        </If>
        <Each of={thread().folders}>
          {(name) => (
            <View class="max-w-full flex-row items-center gap-x-1.5">
              <Icon name="folder" class="size-3.5" />
              <Text class="min-w-0 shrink truncate text-sm text-muted-foreground">{name()}</Text>
            </View>
          )}
        </Each>
        <Text class="text-sm text-muted-foreground" tooltip={<Tip label={fullDate(props.at)} />}>
          {moment(props.at)}
        </Text>
        <If when={thread().laterUntil}>
          <Text class="text-sm text-primary">{t("later.back", { time: moment(thread().laterUntil!, true) })}</Text>
        </If>
      </View>
      <If when={strange(thread())}>
        <Text class="select-text text-sm text-foreground">{address()}</Text>
      </If>
      <If when={all()}>
        <People of={props.message} class="mt-1.5 mb-2 pr-20" />
      </If>
      <Text
        role="header"
        class={`mt-1.5 ${subjects} ${clear ? "pr-28" : ""} select-text text-foreground ${human(thread().kind) ? "font-letter" : ""}`}
      >
        <Marked
          of={thread().found?.subject.length ? thread().found!.subject : [thread().subject || t("draft.untitled")]}
        />
      </Text>
      {/* The mark lies on the stamp and on the paper beside it, in the ink that each needs. */}
      <View class="pointer-events-none absolute top-0 -right-2">
        <If when={marked()}>
          <Postmark at={at()} fresh={struck()} class={MARK} />
        </If>
        <If
          when={human(thread().kind)}
          else={
            <Paid
              of={thread().address}
              name={props.name}
              doubtful={caught(thread())}
              class="top-0 right-0 size-[58px]"
            />
          }
        >
          <Stamp
            of={thread().address}
            name={props.name}
            doubtful={caught(thread())}
            class={`absolute top-0 right-0 rotate-3 ${STAMP}`}
          />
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
    <Text class={`min-w-0 shrink text-pretty text-sm text-blue-ink ${roomForDots} ${props.class ?? ""}`}>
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
