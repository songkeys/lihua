import { keymap, signal, Text, View, type ViewRef } from "nsh";
import { TextView } from "nsh/base";
import { t } from "nsh/i18n";
import { decline } from "../src/approval";
import { edit, post, reply } from "../src/letters";
import type { Draft } from "../src/native";
import { Button } from "../ui/Button";
import { Field } from "../ui/Form";
import { Icon } from "../ui/Icon";
import { SendButtons } from "./Composer";
import { seek } from "./DraftView";
import { DraftFiles } from "./LetterFiles";
import { lettering } from "./MessageView";

export const by = (draft: Draft) => t(`draft.by.${draft.kind}`, { agent: draft.agent ?? "" });

/** A letter an agent wrote, waiting for the user's word. */
export function DraftCard(props: { draft: Draft }) {
  const draft = () => props.draft;
  const declining = signal(false);
  let card!: ViewRef;
  seek(
    () => draft().id,
    () => card,
  );
  return (
    // With some room under it, or the edge of the page would fade its buttons when it is revealed.
    <View ref={card} class="pt-2 pb-7">
      <View
        role="group"
        accessibilityLabel={by(draft())}
        class="overflow-hidden rounded-[14px] border border-agent-line bg-agent-solid"
      >
        <View class="flex-row items-center gap-2 border-b border-agent-line px-4 py-2.5">
          <Icon name="bot" class="tint-agent" />
          <Text class="text-sm font-medium text-agent">{by(draft())}</Text>
          <Text class="truncate min-w-0 flex-1 text-sm text-muted-foreground">{draft().reason}</Text>
        </View>
        <View class="gap-3 px-4 pt-3 pb-4">
          <Recipients draft={draft()} />
          <TextView
            markdown={draft().body}
            options={{ preserveLineBreaks: true, html: false, math: false }}
            classes={lettering}
            selectable
          />
          <DraftFiles files={draft().files} class="border-agent-line" />
          <View class="mt-1 flex-row items-center gap-2">
            <If when={!declining()} else={<Declining draft={draft()} onClose={() => declining.set(false)} />}>
              <SendButtons answers keys={!reply()} onSend={(done) => post(draft(), { done })} />
              <Button label={t("draft.edit")} onPress={() => edit(draft())} />
              <View class="flex-1" />
              <Button kind="quiet" label={t("draft.decline…")} onPress={() => declining.set(true)} />
            </If>
          </View>
        </View>
      </View>
    </View>
  );
}

/** Sends a draft back to the agent, with a word on what to change if the user has one. */
function Declining(props: { draft: Draft; onClose: () => void }) {
  const why = signal("");
  const go = () => decline(props.draft, why());
  // Here the keys that send a letter must not send this one.
  keymap.bind({ "mod+enter": go, "mod+shift+enter": go, escape: props.onClose }, { when: "always", overFocused: true });
  return (
    <>
      <Field
        autoFocus
        label={t("draft.why", { agent: props.draft.agent ?? "" })}
        placeholder={t("draft.why", { agent: props.draft.agent ?? "" })}
        value={why()}
        onChange={why.set}
        onSubmit={go}
        class="flex-1"
      />
      <Button kind="primary" label={t("draft.decline")} onPress={go} />
      <Button label={t("cancel")} onPress={props.onClose} />
    </>
  );
}

/** Leads to a draft that waits below what is in view. */
export function DraftBar(props: { draft: Draft; onPress: () => void }) {
  const draft = () => props.draft;
  return (
    <View class="items-center px-10 pt-1 pb-5">
      <View
        role="button"
        accessibilityLabel={by(draft())}
        onPress={props.onPress}
        class="h-11 w-full max-w-[680px] flex-row items-center gap-2.5 rounded-[12px] border border-agent-line bg-agent-solid px-3.5 shadow-xs"
      >
        <Icon name="bot" class="tint-agent" />
        <Text class="text-sm font-medium text-agent">{by(draft())}</Text>
        <Text class="min-w-0 flex-1 truncate text-sm text-muted-foreground">{draft().body.replace(/\s+/g, " ")}</Text>
        <Icon name="chevron-down" class="tint-agent" />
      </View>
    </View>
  );
}

/** Everyone it goes to, by address: what the user says yes to is all here. */
function Recipients(props: { draft: Draft }) {
  const rows = () => (["to", "cc", "bcc"] as const).filter((how) => props.draft[how].length > 0);
  return (
    <View class="gap-1">
      <Each of={rows()} key={(how) => how}>
        {(how) => (
          <View class="flex-row gap-2">
            <Text class="text-xs text-faint">{t(`compose.${how()}`)}</Text>
            <Text class="select-text min-w-0 flex-1 text-xs text-muted-foreground">
              {props.draft[how()].map(({ name, address }) => (name ? `${name} <${address}>` : address)).join(", ")}
            </Text>
          </View>
        )}
      </Each>
    </View>
  );
}
