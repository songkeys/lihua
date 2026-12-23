import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { Menu } from "nsh/desktop";
import { t } from "nsh/i18n";
import type { Draft, Thread } from "../src/native";
import {
  account,
  accountOf,
  accounts,
  block,
  finish,
  finishMachines,
  machinesOpen,
  page,
  select,
  selected,
  toggleMachines,
  toInbox,
  welcome,
} from "../src/mail";
import { copyCode } from "../src/files";
import { askLater } from "../src/later";
import { openDraft } from "../src/letters";
import { threadItems } from "../src/menus";
import { moment, nameOf, senders, when } from "../src/text";
import { Button, IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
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

/** What can be done to a row without opening it, over its corner while the pointer is there. */
function Quick(props: { children: JSX.Element }) {
  return (
    <View class="absolute top-1.5 right-1.5 hidden flex-row gap-0.5 rounded-[9px] bg-popover-solid p-0.5 shadow-md ring-1 ring-border group-hover:flex">
      {props.children}
    </View>
  );
}

export function ThreadRow(props: { thread: Thread }) {
  const thread = () => props.thread;
  const on = () => selected() === thread().id;
  const other = () => thread().senders.findLast((name) => name) ?? thread().recipients[0] ?? thread().address;
  const done = () => thread().place === "done";
  return (
      <View
        role="button"
        accessibilityLabel={`${senders(thread())}, ${thread().subject}`}
        accessibilityState={{ selected: on() }}
        onPress={() => select(thread().id)}
        onContextMenu={() => void Menu.popup(threadItems(thread()))}
        class={`group flex-row gap-3 px-3 py-2.5 ${surface} ${on() ? "bg-selected hover:bg-selected" : ""}`}
      >
        <If when={thread().unread}>
          <View class="absolute top-[27px] left-[3px] size-1.5 rounded-full bg-primary" accessibilityLabel={t("unread")} />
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
              <Text class="text-xs text-faint">
                {thread().laterUntil && page() === "later" ? moment(thread().laterUntil!) : when(thread().date)}
              </Text>
            </View>
          </View>
          <Text class={`truncate text-sm ${thread().unread ? "text-foreground" : "text-foreground/85"}`}>
            {thread().subject}
          </Text>
          <Text class="truncate text-sm text-faint">
            {thread().snippet}
          </Text>
          <If when={thread().note}>
            <View class="mt-1 flex-row items-center gap-1.5">
              <Icon name="bot" class="size-3 tint-agent" />
              <Text class="truncate flex-1 text-xs text-agent">
                {thread().note!.text}
              </Text>
            </View>
          </If>
          <If when={page() === "screener"}>
            <View class="mt-2 flex-row gap-1.5">
              <Button small label={t("screener.welcome")} icon="check" onPress={() => welcome(thread().id)} />
              <Button small kind="quiet" label={t("screener.block")} onPress={() => block(thread().id)} />
            </View>
          </If>
        </View>
        <If when={page() !== "screener"}>
          <Quick>
            <If
              when={thread().place === "inbox" || thread().place === "later"}
              else={<IconButton small icon="inbox" label={t("act.inbox")} onPress={() => toInbox(thread().id)} />}
            >
              <IconButton small icon="clock" label={t("act.later")} shortcut="h" onPress={() => askLater(thread().id)} />
              <IconButton small icon="check" label={t("act.done")} shortcut="e" onPress={() => finish(thread().id)} />
            </If>
          </Quick>
        </If>
      </View>
  );
}

/** Everything from machines under one line, so it takes one look and one press. */
export function FoldRow(props: { threads: Thread[] }) {
  const names = () => [...new Set(props.threads.map((thread) => thread.senders[0] || thread.address))];
  return (
    <View
      role="button"
      accessibilityLabel={t("machines", { count: props.threads.length })}
      accessibilityState={{ expanded: machinesOpen() }}
      onPress={toggleMachines}
      class={`group mt-2 flex-row items-center gap-3 px-3 py-2 ${surface}`}
    >
      <View class="w-8 flex-row justify-center">
        <Mark name={names()[0]} class="size-5" />
        <If when={names().length > 1}>
          <Mark name={names()[1]} class="-ml-2 size-5" />
        </If>
      </View>
      <View class="min-w-0 flex-1">
        <Text class="text-sm font-medium text-foreground">{t("machines", { count: props.threads.length })}</Text>
        <Text class="truncate text-xs text-faint">
          {names().join(", ")}
        </Text>
      </View>
      <Button small kind="quiet" label={t("machines.done")} onPress={finishMachines} class="hidden group-hover:flex" />
      <Icon name={machinesOpen() ? "chevron-down" : "chevron-right"} class="size-3.5 tint-faint" />
    </View>
  );
}

export function MachineRow(props: { thread: Thread }) {
  const thread = () => props.thread;
  const on = () => selected() === thread().id;
  return (
      <View
        role="button"
        accessibilityLabel={`${thread().senders[0]}, ${thread().subject}`}
        accessibilityState={{ selected: on() }}
        onPress={() => select(thread().id)}
        onContextMenu={() => void Menu.popup(threadItems(thread()))}
        class={`group h-9 flex-row items-center gap-3 px-3 ${surface} ${on() ? "bg-selected hover:bg-selected" : ""}`}
      >
        <If when={thread().unread}>
          <View class="absolute top-[15px] left-[3px] size-1.5 rounded-full bg-primary" accessibilityLabel={t("unread")} />
        </If>
        <View class="w-8 items-center">
          <Mark name={thread().senders[0] || thread().address} />
        </View>
        <Text class="truncate max-w-[116px] shrink-0 text-sm font-medium text-foreground">
          {thread().senders[0] || thread().address}
        </Text>
        <Text class="truncate min-w-0 flex-1 text-sm text-faint">
          {thread().subject}
        </Text>
        <If
          when={thread().code}
          else={
            <>
              <Text class="text-xs text-faint transition-opacity duration-120 group-hover:opacity-0">
                {when(thread().date)}
              </Text>
              <Quick>
                <IconButton small icon="check" label={t("act.done")} shortcut="e" onPress={() => finish(thread().id)} />
              </Quick>
            </>
          }
        >
          <Code code={thread().code!} />
        </If>
      </View>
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
          <Text class="truncate flex-1 text-sm font-medium text-foreground">
            {names()}
          </Text>
          <AccountDot id={draft().accountId} />
          <Text class="text-xs text-faint">{when(draft().sendAt ?? draft().updatedAt)}</Text>
        </View>
        <Text class="truncate text-sm text-foreground/85">
          {draft().subject || t("draft.untitled")}
        </Text>
        <Text class={`truncate text-sm ${draft().error ? "text-destructive" : "text-faint"}`}>
          {draft().error || draft().body.replace(/\s+/g, " ") || t("draft.empty")}
        </Text>
      </View>
    </View>
  );
}
