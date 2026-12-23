import { Text, View } from "nsh";
import { t } from "nsh/i18n";
import { page, query, select, waiting } from "../src/mail";
import { nameOf } from "../src/text";
import { Icon } from "../ui/Icon";

/** Letters agents wrote that go nowhere without the user's word. There only when there are some. */
export function Waiting() {
  return (
    <If when={page() === "inbox" && query() === null && waiting().length > 0}>
      <View class="mb-2 overflow-hidden rounded-[12px] border border-agent-line bg-agent-soft">
        <Text class="px-3 pt-2.5 pb-1 text-xs font-medium text-agent">
          {t("waiting.title", { count: waiting().length })}
        </Text>
        <View class="px-1 pb-1">
          <Each of={waiting()} key={(d) => d.id}>
            {(draft) => (
              <View
                role="button"
                accessibilityLabel={draft().subject}
                onPress={() => select(draft().threadId, draft().id)}
                class="h-8 flex-row items-center gap-2 rounded-[8px] px-2 hover:bg-agent-soft active:bg-agent-soft"
              >
                <Icon name="bot" class="size-3.5 tint-agent" />
                <Text class="truncate shrink text-sm text-foreground">
                  {t("waiting.to", { name: draft().to.map(nameOf).join(", ") })}
                </Text>
                <Text class="truncate flex-1 text-sm text-muted-foreground">
                  {draft().subject}
                </Text>
                <Icon name="chevron-right" class="size-3.5 tint-faint" />
              </View>
            )}
          </Each>
        </View>
      </View>
    </If>
  );
}
