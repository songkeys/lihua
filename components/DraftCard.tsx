import { effect, Text, View, type ViewRef } from "nsh";
import { t } from "nsh/i18n";
import { decline } from "../src/approval";
import { openDraft, post, reply } from "../src/letters";
import { sought } from "../src/mail";
import type { Draft } from "../src/native";
import { nameOf } from "../src/text";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";

/** A letter an agent wrote, waiting for the user's word. */
export function DraftCard(props: { draft: Draft }) {
  const draft = () => props.draft;
  let card!: ViewRef;
  effect(() => {
    if (sought() === draft().id) card.reveal({ vertical: "nearest" });
  });
  return (
    <View
      ref={card}
      role="group"
      accessibilityLabel={t("draft.by", { agent: draft().agent ?? "" })}
      class="mt-2 mb-3 overflow-hidden rounded-[14px] border border-agent-line bg-agent-solid"
    >
      <View class="flex-row items-center gap-2 border-b border-agent-line px-4 py-2.5">
        <Icon name="bot" class="tint-agent" />
        <Text class="text-sm font-medium text-agent">{t("draft.by", { agent: draft().agent ?? "" })}</Text>
        <Text class="truncate min-w-0 flex-1 text-sm text-muted-foreground">
          {draft().reason}
        </Text>
      </View>
      <View class="gap-3 px-4 pt-3 pb-4">
        <Text class="text-xs text-faint">{t("to", { names: draft().to.map(nameOf).join(", ") })}</Text>
        <Text class="select-text text-base text-foreground">
          {draft().body}
        </Text>
        <View class="mt-1 flex-row items-center gap-2">
          <Button
            kind="primary"
            label={t("draft.send")}
            shortcut={reply() ? undefined : "mod+enter"}
            onPress={() => post(draft().id)}
          />
          <Button label={t("draft.edit")} onPress={() => openDraft(draft())} />
          <View class="flex-1" />
          <Button kind="quiet" label={t("draft.decline")} onPress={() => decline(draft())} />
        </View>
      </View>
    </View>
  );
}
