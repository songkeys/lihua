import { type JSX, Text, untracked, View } from "nsh";
import { t } from "nsh/i18n";
import { accountOf, accounts, caught, leaving, strange } from "../src/mail";
import type { Note as Noted, Thread } from "../src/native";
import { aloud, assistant, domainOf, fullDate, moment, unbroken } from "../src/text";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import { Lead } from "../ui/Lead";
import { roomForDots } from "../ui/line";
import { Tip } from "../ui/Tip";
import { Postmark } from "./Postmark";
import { Marked } from "./rows";
import { Paid, Stamp } from "./Stamp";

/** Under its last line there is room for what hangs below it, which would be cut off in the taller typefaces. */
const subjects = "-mb-1.5 pr-20 pb-1.5 text-2xl font-semibold tracking-[-0.016em] text-pretty";

/** How the subject of a letter is set that the user wrote. */
export const ownSubject = `mt-1.5 font-letter text-blue-ink ${subjects}`;

/** How wide a letter's stamp is. */
export const STAMP = "w-[60px]";

/** The top of a letter: who wrote it, when, what about, and its stamp. Whoever wants to know more about the people presses on the name. */
export function Head(props: {
  thread: Thread;
  name: string;
  /** Written out where the name alone says too little: all of it for a stranger, and for a machine where it is from. */
  address: string;
  at: number;
  onPress: () => void;
  expanded: boolean;
  children: JSX.Element;
}) {
  const thread = () => props.thread;
  const domain = () => domainOf(props.address);
  /** Whether the mark comes down now. */
  const struck = () => leaving().some((one) => one.id === thread().id && one.to === "done");
  const marked = () => struck() || thread().place === "done";
  const at = () => (struck() ? Date.now() : (thread().doneAt ?? thread().date));
  /** A title is not set anew under a mark that comes down on it. */
  const clear = untracked(marked);
  return (
    <View class="min-h-[76px]">
      <View class="flex-row flex-wrap items-center gap-x-2 pr-20">
        <View
          role="button"
          accessibilityState={{ expanded: props.expanded }}
          onPress={props.onPress}
          class={`-ml-2 max-w-full flex-row items-center gap-1 rounded-full px-2 py-px transition-colors duration-120 hover:bg-hover ${focus}`}
        >
          <Text class="truncate shrink text-base font-semibold text-foreground">{props.name}</Text>
          <Icon name="chevron-down" class="size-3.5" />
        </View>
        <If when={thread().kind !== "person" && !strange(thread()) && props.name !== domain()}>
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
        <Text class="text-sm text-muted-foreground" tooltip={<Tip label={fullDate(props.at)} />}>
          {moment(props.at)}
        </Text>
        <If when={thread().laterUntil}>
          <Text class="text-sm text-primary">{t("later.back", { time: moment(thread().laterUntil!, true) })}</Text>
        </If>
      </View>
      <If when={strange(thread())}>
        <Text class="select-text text-sm text-foreground">{props.address}</Text>
      </If>
      {props.children}
      <Text
        role="header"
        class={`mt-1.5 ${subjects} ${clear ? "pr-28" : ""} select-text text-foreground ${thread().kind === "person" ? "font-letter" : ""}`}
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
          when={thread().kind === "person"}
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
