import { type PressEvent, Text, View } from "nsh";
import { Menu } from "nsh/desktop";
import { t } from "nsh/i18n";
import type { Draft, Thread } from "../src/native";
import {
  account,
  accountOf,
  accounts,
  block,
  counts,
  filed,
  finish,
  FOLD,
  isOn,
  machinesOpen,
  page,
  pickAlso,
  picks,
  pickTo,
  select,
  selected,
  sweep,
  toggleMachines,
  toInbox,
  welcome,
} from "../src/mail";
import { copyCode } from "../src/files";
import { askLater } from "../src/later";
import { openDraft, sending, stuck } from "../src/letters";
import { threadItems } from "../src/menus";
import { explain, nameOf, senders, when } from "../src/text";
import { Button, IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { type Sides, Swipe } from "../ui/Swipe";
import { Mark, Stamp } from "./Stamp";

const surface = "rounded-[10px] hover:bg-hover active:bg-press";

export const Label = (props: { text: string }) => (
  <Text class="px-3 pt-4 pb-1.5 text-xs font-medium text-faint">{props.text}</Text>
);

/** A thread's account, as faint as it can be and still be told. */
function AccountDot(props: { id: string }) {
  return (
    <If when={!account() && accounts().length > 1}>
      <View
        class={`size-1.5 shrink-0 rounded-full bg-account-${(accountOf(props.id)?.color ?? 0) + 1}`}
        accessibilityLabel={accountOf(props.id)?.label}
      />
    </If>
  );
}

/** Opens a thread, or picks it along with others the way lists on the desktop do. */
function press(id: string, { modifiers }: PressEvent) {
  if (modifiers.shift) pickTo(id);
  else if (modifiers.platform || modifiers.control) pickAlso(id);
  else select(id);
}

/** What a menu over a row is about: all that were picked, if it is one of them. */
const among = (thread: Thread) => (picks().some((one) => one.id === thread.id) ? picks() : [thread]);

/** What two fingers do to a row: what its buttons do, on the side they push it to. */
const sides = (thread: Thread): Sides => {
  const them = () => among(thread);
  if (page() === "screener")
    return {
      right: { icon: "check", tone: "primary", run: () => welcome(them()) },
      left: { icon: "ban", tone: "destructive", run: () => block(them()) },
    };
  if (filed(thread)) return { right: { icon: "inbox", tone: "primary", run: () => toInbox(them()) } };
  return {
    right: { icon: "check", tone: "done", run: () => finish(them()) },
    left: { icon: "clock", tone: "plain", asks: true, run: () => askLater(them()) },
  };
};

/** What can be done to a row without opening it, over its corner while the pointer is there. */
function Quick(props: { thread: Thread; later?: boolean }) {
  const thread = () => props.thread;
  return (
    <View class="absolute top-1.5 right-1.5 hidden flex-row gap-0.5 rounded-[9px] bg-popover-solid p-0.5 shadow-md ring-1 ring-border group-hover:flex">
      <If
        when={thread().place === "inbox" || thread().place === "later"}
        else={<IconButton small icon="inbox" label={t("act.inbox")} onPress={() => toInbox([thread()])} />}
      >
        <If when={props.later}>
          <IconButton small icon="clock" label={t("act.later")} shortcut="h" onPress={() => askLater([thread()])} />
        </If>
        <IconButton small icon="check" label={t("act.done")} shortcut="e" onPress={() => finish([thread()])} />
      </If>
    </View>
  );
}

export function ThreadRow(props: { thread: Thread; at: string }) {
  const thread = () => props.thread;
  const on = () => isOn(thread().id);
  const other = () => thread().senders.findLast((name) => name) ?? thread().recipients[0] ?? thread().address;
  const done = () => thread().place === "done";
  return (
    <Swipe id={thread().id} sides={sides(thread())}>
      <View
        role="button"
        accessibilityLabel={`${thread().unread ? `${t("unread")}, ` : ""}${senders(thread())}, ${thread().subject}`}
        accessibilityState={{ selected: on() }}
        onPress={(e) => press(thread().id, e)}
        onContextMenu={() => void Menu.popup(threadItems(among(thread())))}
        class={`group flex-row gap-3 px-3 py-2.5 ${surface} ${on() ? "bg-selected hover:bg-selected" : ""}`}
      >
        <If when={thread().unread && thread().kind === "person"}>
          <View class="absolute top-[27px] left-[3px] size-1.5 rounded-full bg-primary" />
        </If>
        <If
          when={thread().kind === "person"}
          else={
            <View class="w-8 items-center pt-0.5">
              <Mark name={other()} class="size-8" />
            </View>
          }
        >
          <Stamp name={other()} address={thread().address} cancelled={done()} class="mt-0.5" />
        </If>
        <View class="min-w-0 flex-1">
          <View class="h-[18px] flex-row items-center gap-1.5">
            <Text
              class={`truncate shrink text-sm text-foreground ${thread().unread ? "font-semibold" : "font-medium"}`}
            >
              {senders(thread())}
            </Text>
            <If when={thread().count > 1}>
              <Text class="text-xs text-faint">{thread().count}</Text>
            </If>
            <If when={thread().pinned}>
              <Icon name="pin" class="size-3 tint-faint" />
            </If>
            <If when={thread().muted}>
              <Icon name="bell-off" class="size-3 tint-faint" />
            </If>
            <If when={thread().hasAttachments}>
              <Icon name="paperclip" class="size-3 tint-faint" />
            </If>
            <View class="flex-1" />
            <View
              class={`flex-row items-center gap-1.5 transition-opacity duration-120 ${page() === "screener" ? "" : "group-hover:opacity-0"}`}
            >
              <AccountDot id={thread().accountId} />
              <Text class="text-xs text-faint">{props.at}</Text>
            </View>
          </View>
          <Text class={`truncate text-sm ${thread().unread ? "text-foreground" : "text-foreground/85"}`}>
            {thread().subject}
          </Text>
          <Text class="truncate text-sm text-faint">{thread().snippet}</Text>
          <If when={thread().note}>
            <View class="mt-1 flex-row items-center gap-1.5">
              <Icon name="bot" class="size-3 tint-agent" />
              <Text class="truncate flex-1 text-xs text-muted-foreground">{thread().note!.text}</Text>
            </View>
          </If>
          <If when={page() === "screener"}>
            <View class="mt-2 flex-row gap-1.5">
              <Button small label={t("screener.welcome")} icon="check" onPress={() => welcome([thread()])} />
              <Button small kind="quiet" label={t("screener.block")} onPress={() => block([thread()])} />
            </View>
          </If>
        </View>
        <If when={page() !== "screener" && !picks().length}>
          <Quick thread={thread()} later />
        </If>
      </View>
    </Swipe>
  );
}

/** Everything from machines under one line, so it takes one look and one press. */
export function FoldRow(props: { threads: Thread[]; onPress?: () => void }) {
  const names = () => [...new Set(props.threads.map((thread) => thread.senders[0] || thread.address))];
  const on = () => selected() === FOLD;
  return (
    <Swipe id={FOLD} sides={{ right: { icon: "check", tone: "done", run: () => sweep("machines") } }}>
      <View
        role="button"
        accessibilityLabel={t("machines", { count: counts().machines })}
        accessibilityState={{ expanded: machinesOpen(), selected: on() }}
        onPress={props.onPress ?? toggleMachines}
        class={`group flex-row items-center gap-3 px-3 py-2 ${surface} ${on() ? "bg-selected hover:bg-selected" : ""}`}
      >
        <View class="w-8 flex-row justify-center">
          <Mark name={names()[0]} class="size-[18px]" />
          <If when={names().length > 1}>
            <Mark name={names()[1]} class="-ml-1 size-[18px]" />
          </If>
        </View>
        <View class="min-w-0 flex-1">
          <Text class="text-sm font-medium text-foreground">{t("machines", { count: counts().machines })}</Text>
          <Text class="truncate text-xs text-faint">{names().join(", ")}</Text>
        </View>
        <Button
          small
          kind="quiet"
          label={t("machines.done")}
          onPress={() => sweep("machines")}
          class={on() ? "" : "hidden group-hover:flex"}
        />
        <Icon name={machinesOpen() ? "chevron-down" : "chevron-right"} class="size-3.5 tint-faint" />
      </View>
    </Swipe>
  );
}

export function MachineRow(props: { thread: Thread; at: string }) {
  const thread = () => props.thread;
  const on = () => isOn(thread().id);
  return (
    <Swipe id={thread().id} sides={sides(thread())}>
      <View
        role="button"
        accessibilityLabel={`${thread().unread ? `${t("unread")}, ` : ""}${thread().senders[0]}, ${thread().subject}`}
        accessibilityState={{ selected: on() }}
        onPress={(e) => press(thread().id, e)}
        onContextMenu={() => void Menu.popup(threadItems(among(thread())))}
        class={`group h-9 flex-row items-center gap-3 px-3 ${surface} ${on() ? "bg-selected hover:bg-selected" : ""}`}
      >
        <View class="w-8 items-center">
          <Mark name={thread().senders[0] || thread().address} />
        </View>
        <Text
          class={`truncate max-w-[140px] shrink-0 text-sm ${thread().unread ? "font-medium text-foreground" : "text-muted-foreground"}`}
        >
          {thread().senders[0] || thread().address}
        </Text>
        <Text class="truncate min-w-0 flex-1 text-sm text-faint">{thread().subject}</Text>
        <If
          when={thread().code}
          else={
            <>
              <Text class="text-xs text-faint transition-opacity duration-120 group-hover:opacity-0">{props.at}</Text>
              <If when={!picks().length}>
                <Quick thread={thread()} />
              </If>
            </>
          }
        >
          <Code code={thread().code!} />
        </If>
      </View>
    </Swipe>
  );
}

/** A sign-in code, ready to copy. */
export function Code(props: { code: string }) {
  return (
    <View
      role="button"
      accessibilityLabel={t("code.copy", { code: props.code })}
      onPress={() => copyCode(props.code)}
      class="h-6 flex-row items-center gap-1.5 rounded-[7px] bg-primary-soft px-2 active:opacity-70"
    >
      <Text class="text-sm font-semibold text-primary" style={{ fontVariant: ["tabular-nums"], letterSpacing: 0.6 }}>
        {props.code}
      </Text>
      <Icon name="copy" class="size-3 tint-primary" />
    </View>
  );
}

export function DraftRow(props: { draft: Draft }) {
  const draft = () => props.draft;
  const names = () => draft().to.map(nameOf).join(", ") || t("draft.nobody");
  const on = () => selected() === draft().id;
  const at = () => {
    if (sending(draft())) return t("said.sending");
    return draft().state === "declined" ? t("draft.declined") : when(draft().sendAt ?? draft().updatedAt);
  };
  const under = () => {
    const { state, error, body } = draft();
    if (state === "unsure") return t("draft.unsure");
    if (error) return state === "failed" ? explain(error) : t("draft.offline");
    return body.replace(/\s+/g, " ") || t("draft.empty");
  };
  return (
    <View
      role="button"
      accessibilityLabel={`${names()}, ${draft().subject}`}
      accessibilityState={{ selected: on() }}
      onPress={() => openDraft(draft())}
      class={`flex-row gap-3 px-3 py-2.5 ${surface} ${on() ? "bg-selected hover:bg-selected" : ""}`}
    >
      <Stamp name={names()} address={draft().to[0]?.address ?? ""} class="mt-0.5" />
      <View class="min-w-0 flex-1">
        <View class="h-[18px] flex-row items-center gap-1.5">
          <Text class="truncate shrink text-sm font-medium text-foreground">{names()}</Text>
          <If when={draft().agent}>
            <Icon name="bot" class="size-3 tint-agent" />
            <Text class="shrink-0 text-xs text-agent">{draft().agent}</Text>
          </If>
          <View class="flex-1" />
          <AccountDot id={draft().accountId} />
          <If when={draft().state === "queued" && !sending(draft())}>
            <Icon name="clock" class="size-3 tint-faint" />
          </If>
          <Text class="text-xs text-faint">{at()}</Text>
        </View>
        <Text class="truncate text-sm text-foreground/85">{draft().subject || t("draft.untitled")}</Text>
        <Text class={`truncate text-sm ${stuck(draft()) ? "text-destructive" : "text-faint"}`}>{under()}</Text>
      </View>
    </View>
  );
}
