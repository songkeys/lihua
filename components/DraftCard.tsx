import { effect, Text, View, type ViewRef } from "nsh";
import { TextView } from "nsh/base";
import { t } from "nsh/i18n";
import { decline } from "../src/approval";
import { openFile } from "../src/files";
import { openDraft, post, reply } from "../src/letters";
import { sought } from "../src/mail";
import type { Draft } from "../src/native";
import { nameOf, size } from "../src/text";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { lettering } from "./MessageView";

/** A letter an agent wrote, waiting for the user's word. */
export function DraftCard(props: { draft: Draft }) {
  const draft = () => props.draft;
  let card!: ViewRef;
  effect(() => {
    if (sought() === draft().id) card.reveal({ vertical: "nearest" });
  });
  return (
    // With some room under it, or the edge of the page would fade its buttons when it is revealed.
    <View ref={card} class="pt-2 pb-7">
      <View
        role="group"
        accessibilityLabel={t("draft.by", { agent: draft().agent ?? "" })}
        class="overflow-hidden rounded-[14px] border border-agent-line bg-agent-solid"
      >
        <View class="flex-row items-center gap-2 border-b border-agent-line px-4 py-2.5">
          <Icon name="bot" class="tint-agent" />
          <Text class="text-sm font-medium text-agent">{t("draft.by", { agent: draft().agent ?? "" })}</Text>
          <Text class="truncate min-w-0 flex-1 text-sm text-muted-foreground">{draft().reason}</Text>
        </View>
        <View class="gap-3 px-4 pt-3 pb-4">
          <Text class="text-xs text-faint">{t("to", { names: draft().to.map(nameOf).join(", ") })}</Text>
          <TextView
            markdown={draft().body}
            options={{ preserveLineBreaks: true, html: false, math: false }}
            classes={lettering}
            selectable
          />
          <If when={draft().files.length}>
            <View class="flex-row flex-wrap gap-2">
              <Each of={draft().files} key={(file) => file.path}>
                {(file) => (
                  <View
                    role="button"
                    accessibilityLabel={`${file().name}, ${size(file().size)}`}
                    onPress={() => void openFile(file().path)}
                    class="h-8 flex-row items-center gap-2 rounded-[8px] border border-agent-line bg-background px-2.5 hover:bg-hover"
                  >
                    <Icon name="paperclip" class="size-3.5" />
                    <Text class="max-w-52 truncate text-sm text-foreground">{file().name}</Text>
                    <Text class="text-xs text-faint">{size(file().size)}</Text>
                  </View>
                )}
              </Each>
            </View>
          </If>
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
    </View>
  );
}
