import type { JSX, ScrollRef } from "nsh";
import { cleanup, effect, keymap, Scroll, signal, Text, View } from "nsh";
import { Menu } from "nsh/desktop";
import { t } from "nsh/i18n";
import { askLater } from "../src/later";
import { reply, sentOff } from "../src/letters";
import {
  accountOf,
  block,
  conversation,
  drafts,
  filed,
  finish,
  picks,
  selected,
  sought,
  strange,
  toggleMute,
  togglePin,
  toInbox,
  welcome,
} from "../src/mail";
import { threadItems } from "../src/menus";
import type { Conversation, Draft, Thread } from "../src/native";
import { openOriginal, original, unsubscribe } from "../src/reader";
import { moment } from "../src/text";
import { Button, IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { Desk } from "./Desk";
import { DraftBar, DraftCard } from "./DraftCard";
import { DraftView } from "./DraftView";
import { MessageView } from "./MessageView";
import { Original } from "./Original";
import { Postmark } from "./Postmark";
import { ReplyBar } from "./ReplyBar";
import { Code } from "./rows";
import { Several } from "./Several";
import { Trace } from "./Trace";

export function Reader() {
  const draft = () => drafts().find((d) => d.id === selected());
  return (
    <View class="min-w-0 flex-1 bg-background">
      <If when={!conversation()}>
        <If when={draft()} else={picks().length ? <Several threads={picks()} /> : <Desk />}>
          {(draft) => <Alone draft={draft()} />}
        </If>
      </If>
      <Each of={conversation() ? [conversation()!] : []} key={(open) => open.thread.id}>
        {(open) => <Letters open={open()} />}
      </Each>
    </View>
  );
}

function Letters(props: { open: Conversation }) {
  const shown = () => props.open.messages.find((m) => m.id === original());
  return (
    <View class="flex-1">
      <Bar open={props.open} />
      <If when={shown()} else={<Conversed open={props.open} />}>
        {(message) => <Original message={message()} />}
      </If>
    </View>
  );
}

/** The column letters are read in. `onView` hears how far down it can be seen. */
function Sheet(props: { children: JSX.Element; onView?: (bottom: number) => void }) {
  let scroll!: ScrollRef;
  let top = 0;
  let height = 0;
  const turn = (by: number) => () => !reply() && scroll.scrollTo({ y: top + by * height, animated: true });
  keymap.bind({ space: turn(0.85), "shift+space": turn(-0.85) }, { repeat: true });
  return (
    <Scroll
      ref={scroll}
      class="flex-1"
      // As much room at the end as the reply bar takes: a letter can be brought into view while the bar comes in.
      contentClass="items-center px-10 pt-3 pb-17"
      fadingEdgeLength={{ start: 10, end: 28 }}
      onScroll={(e) => {
        top = e.offset.y;
        props.onView?.(top + height);
      }}
      onLayout={(e) => {
        height = e.bounds.size.height;
        props.onView?.(top + height);
      }}
    >
      <View class="w-full max-w-[680px]">{props.children}</View>
    </Scroll>
  );
}

const Subject = (props: { of: string }) => (
  <Text class="select-text font-letter text-2xl font-semibold text-foreground">{props.of || t("draft.untitled")}</Text>
);

/** The account a letter is in. */
const Account = (props: { id: string }) => (
  <>
    <View class={`size-1.5 rounded-full bg-account-${(accountOf(props.id)?.color ?? 0) + 1}`} />
    <Text class="text-xs text-faint">{accountOf(props.id)?.label}</Text>
  </>
);

/** A draft by itself: it answers nothing, or was picked among the drafts. */
function Alone(props: { draft: Draft }) {
  const draft = () => props.draft;
  return (
    <View class="flex-1">
      <View class="h-[52px] shrink-0" desktop={{ windowDrag: true }} />
      <Sheet>
        <Subject of={draft().subject} />
        <View class="mt-2 mb-5 flex-row items-center gap-1.5">
          <Account id={draft().accountId} />
        </View>
        <If when={draft().state === "waiting"} else={<DraftView draft={draft()} first />}>
          <DraftCard draft={draft()} />
        </If>
      </Sheet>
    </View>
  );
}

/** How much of a draft has to be in view to say it can be seen: who wrote it, and how it begins. */
const ENOUGH = 120;

function Conversed(props: { open: Conversation }) {
  const thread = () => props.open.thread;
  const messages = () => props.open.messages;
  const last = messages().at(-1)?.id;
  const list = () => messages().findLast((m) => m.kind === "newsletter" && m.unsubscribe);
  const page = () => messages().findLast((m) => m.kind !== "person" && m.designed);
  // A draft that is being changed is in the composer, not twice on the page.
  const written = () => drafts().filter((draft) => draft.threadId === thread().id && draft.id !== reply()?.kept()?.id);
  const waiting = () => written().filter((draft) => draft.state === "waiting");
  // One that waits further down than can be seen is led to from the bottom of
  // the page, and by the keys that would send it: the user's word is on what
  // they could read.
  const bottom = signal(Infinity);
  const start = signal(0);
  const below = () => (!reply() && start() > bottom() - ENOUGH ? waiting()[0] : undefined);
  const show = () => sought.set(below()!.id);
  effect(() => {
    if (!below()) return;
    cleanup(keymap.bind({ "mod+enter": show, "mod+shift+enter": show }, { when: "always", overFocused: true }));
  });
  const leaving = () => written().filter((draft) => draft.kind === "reply" && sentOff(draft));
  // What was read already waits as one line each, up to the newest message.
  const folded = signal(
    new Set(
      messages()
        .filter((m) => !m.unread && m.id !== last)
        .map((m) => m.id),
    ),
  );
  const toggle = (id: string) =>
    folded.update((now) => {
      const next = new Set(now);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  return (
    <View class="flex-1">
      <Sheet onView={bottom.set}>
        <View class="flex-row items-start gap-4">
          <View class="flex-1">
            <Subject of={thread().subject} />
            <View class="mt-2 flex-row items-center gap-1.5">
              <Account id={thread().accountId} />
              <If when={thread().laterUntil}>
                <Text class="text-xs text-faint">·</Text>
                <Text class="text-xs text-faint">{t("later.back", { time: moment(thread().laterUntil!, true) })}</Text>
              </If>
              <If when={list()}>
                {(message) => (
                  <If
                    when={!props.open.activity.some((a) => a.verb === "unsubscribe")}
                    else={<Text class="ml-1 text-xs text-faint">{t("unsubscribed")}</Text>}
                  >
                    <Aside label={t("act.unsubscribe")} onPress={() => void unsubscribe(message())} />
                  </If>
                )}
              </If>
              <If when={page()}>
                {(message) => <Aside label={t("act.original")} onPress={() => openOriginal(message())} />}
              </If>
              <If when={thread().code}>
                <View class="ml-1">
                  <Code code={thread().code!} />
                </View>
              </If>
            </View>
          </View>
          <If when={thread().place === "done"}>
            <Postmark
              at={props.open.activity.find((a) => a.verb === "done" && !a.undone)?.at ?? thread().date}
              label={t("page.done")}
              class="-mt-2"
            />
          </If>
        </View>
        <If when={thread().note}>
          <View class="mt-4 flex-row gap-2.5 rounded-[10px] bg-agent-soft px-3 py-2.5">
            <Icon name="bot" class="mt-px tint-agent" />
            <Text class="select-text flex-1 text-sm text-foreground">{thread().note!.text}</Text>
            <Text class="text-xs/[18px] text-agent">{thread().note!.agent ?? t("you")}</Text>
          </View>
        </If>
        <View class="mt-5">
          <Each of={messages()} key={(message) => message.id}>
            {(message, index) => (
              <MessageView
                message={message()}
                first={index() === 0}
                open={!folded().has(message().id)}
                onToggle={messages().length > 1 ? () => toggle(message().id) : undefined}
              />
            )}
          </Each>
        </View>
        <Each of={[...leaving(), ...waiting()]} key={(draft) => draft.id}>
          {(draft) => (
            // One that gets the user's word stays where it is and turns into the letter that leaves.
            <View onLayout={(e) => draft().id === waiting()[0]?.id && start.set(e.bounds.origin.y)}>
              <If when={draft().state === "waiting"} else={<DraftView draft={draft()} />}>
                <DraftCard draft={draft()} />
              </If>
            </View>
          )}
        </Each>
        <Trace activity={props.open.activity} />
      </Sheet>
      <If when={below()} else={<ReplyBar open={props.open} />}>
        {(draft) => <DraftBar draft={draft()} onPress={show} />}
      </If>
    </View>
  );
}

/** Something the letter lets one do, set as small as its date. */
function Aside(props: { label: string; onPress: () => void }) {
  return (
    <Text role="button" onPress={props.onPress} class="ml-1 text-xs text-faint underline hover:text-foreground">
      {props.label}
    </Text>
  );
}

function Bar(props: { open: Conversation }) {
  const thread = () => props.open.thread;
  return (
    <View class="h-[52px] shrink-0 flex-row items-center gap-1 px-3" desktop={{ windowDrag: true }}>
      <View class="flex-1" />
      <IconButton
        icon="pin"
        label={t(thread().pinned ? "act.unpin" : "act.pin")}
        shortcut="p"
        on={thread().pinned}
        onPress={() => togglePin()}
      />
      <If when={thread().muted}>
        <IconButton icon="bell-off" label={t("act.unmute")} on onPress={() => toggleMute()} />
      </If>
      <IconButton
        icon="ellipsis"
        label={t("act.more")}
        onPress={() => void Menu.popup(threadItems([thread()], true))}
      />
      <View class="mx-1 h-4 w-px bg-border" />
      <If when={strange(thread())} else={<Filing thread={thread()} />}>
        <Button kind="quiet" icon="check" label={t("screener.welcome")} shortcut="y" onPress={() => welcome()} />
        <Button kind="quiet" icon="ban" label={t("screener.block")} shortcut="n" onPress={() => block()} />
      </If>
    </View>
  );
}

const Filing = (props: { thread: Thread }) => (
  <If
    when={!filed(props.thread)}
    else={<Button kind="quiet" icon="inbox" label={t("act.inbox")} onPress={() => toInbox()} />}
  >
    <Button kind="quiet" icon="clock" label={t("act.later")} shortcut="h" onPress={() => askLater()} />
    <Button
      kind="quiet"
      icon="check"
      iconClass="tint-done"
      label={t("act.done")}
      shortcut="e"
      onPress={() => finish()}
    />
  </If>
);
