import { Scroll, signal, Text, View } from "nsh";
import { Menu } from "nsh/desktop";
import { t } from "nsh/i18n";
import { askLater } from "../src/later";
import { accountOf, conversation, finish, toggleMute, togglePin, toInbox } from "../src/mail";
import { threadItems } from "../src/menus";
import type { Conversation } from "../src/native";
import { moment } from "../src/text";
import { Button, IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { Desk } from "./Desk";
import { DraftCard } from "./DraftCard";
import { MessageView } from "./MessageView";
import { ReplyBar } from "./ReplyBar";
import { Code } from "./rows";

export function Reader() {
  return (
    <View class="min-w-0 flex-1 bg-background">
      <If when={!conversation()}>
        <Desk />
      </If>
      <Each of={conversation() ? [conversation()!] : []} key={(open) => open.thread.id}>
        {(open) => <Letters open={open()} />}
      </Each>
    </View>
  );
}

function Letters(props: { open: Conversation }) {
  const thread = () => props.open.thread;
  const messages = () => props.open.messages;
  const last = messages().at(-1)?.id;
  // The newest message and what was not read yet are open; the rest wait as one line each.
  const unfolded = signal(new Set(messages().filter((m) => m.unread || m.id === last).map((m) => m.id)));
  const toggle = (id: string) =>
    unfolded.update((open) => {
      const next = new Set(open);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  return (
    <View class="flex-1">
      <Bar open={props.open} />
      <Scroll class="flex-1" contentClass="items-center px-10 pt-3 pb-10" fadingEdgeLength={{ start: 10, end: 28 }}>
        <View class="w-full max-w-[680px]">
          <View class="flex-row items-start gap-4">
            <Text class="select-text flex-1 font-letter text-2xl font-semibold text-foreground">
              {thread().subject || t("draft.untitled")}
            </Text>
            <If when={thread().place === "done"}>
              <Postmark at={props.open.activity.find((a) => a.verb === "done" && !a.undone)?.at ?? thread().date} />
            </If>
          </View>
          <View class="mt-2 flex-row items-center gap-1.5">
            <View class={`size-1.5 rounded-full bg-account-${(accountOf(thread().accountId)?.color ?? 0) + 1}`} />
            <Text class="text-xs text-faint">{accountOf(thread().accountId)?.label}</Text>
            <If when={thread().laterUntil}>
              <Text class="text-xs text-faint">· {t("later.back", { time: moment(thread().laterUntil!) })}</Text>
            </If>
            <If when={thread().code}>
              <View class="ml-1">
                <Code code={thread().code!} />
              </View>
            </If>
          </View>
          <If when={thread().note}>
            <View class="mt-4 flex-row gap-2.5 rounded-[10px] bg-agent-soft px-3 py-2.5">
              <Icon name="bot" class="mt-px tint-agent" />
              <Text class="select-text flex-1 text-sm text-foreground">
                {thread().note!.text}
              </Text>
              <Text class="text-xs/[18px] text-agent">{thread().note!.agent ?? t("you")}</Text>
            </View>
          </If>
          <View class="mt-5">
            <Each of={messages()} key={(message) => message.id}>
              {(message, index) => (
                <MessageView
                  message={message()}
                  first={index() === 0}
                  open={unfolded().has(message().id)}
                  onToggle={messages().length > 1 ? () => toggle(message().id) : undefined}
                />
              )}
            </Each>
          </View>
          <Each of={props.open.drafts.filter((draft) => draft.state === "waiting")} key={(draft) => draft.id}>
            {(draft) => <DraftCard draft={draft()} />}
          </Each>
        </View>
      </Scroll>
      <ReplyBar open={props.open} />
    </View>
  );
}

function Bar(props: { open: Conversation }) {
  const thread = () => props.open.thread;
  const filed = () => thread().place !== "inbox" && thread().place !== "later";
  return (
    <View class="h-[52px] shrink-0 flex-row items-center gap-1 px-3" desktop={{ windowDrag: true }}>
      <View class="flex-1" />
      <IconButton
        icon={thread().pinned ? "pin-off" : "pin"}
        label={t(thread().pinned ? "act.unpin" : "act.pin")}
        shortcut="p"
        on={thread().pinned}
        onPress={() => togglePin()}
      />
      <If when={thread().muted}>
        <IconButton icon="bell-off" label={t("act.unmute")} on onPress={() => toggleMute()} />
      </If>
      <IconButton icon="ellipsis" label={t("act.more")} onPress={() => void Menu.popup(threadItems(thread(), true))} />
      <View class="mx-1 h-4 w-px bg-border" />
      <If
        when={!filed()}
        else={<Button kind="quiet" icon="inbox" label={t("act.inbox")} onPress={() => toInbox()} />}
      >
        <Button kind="quiet" icon="clock" label={t("act.later")} shortcut="h" onPress={() => askLater()} />
        <Button kind="quiet" icon="check" iconClass="tint-done" label={t("act.done")} shortcut="e" onPress={() => finish()} />
      </If>
    </View>
  );
}

/** What the post office leaves on a letter it is done with. */
function Postmark(props: { at: number }) {
  const at = () => new Date(props.at);
  const two = (n: number) => String(n).padStart(2, "0");
  return (
    <View
      class="-mt-2 size-[72px] shrink-0 -rotate-12 items-center justify-center rounded-full border-[1.5px] border-done opacity-60"
      accessibilityLabel={t("page.done")}
    >
      <View class="size-[62px] items-center justify-center rounded-full border border-done">
        <Text class="text-[8px]/[10px] font-semibold tracking-[0.12em] text-done">LIHUA</Text>
        <Text class="font-letter text-[12px]/[17px] font-semibold text-done">
          {`${two(at().getMonth() + 1)}.${two(at().getDate())}`}
        </Text>
        <Text class="text-[8px]/[10px] font-semibold tracking-[0.12em] text-done">{t("page.done").toUpperCase()}</Text>
      </View>
    </View>
  );
}
