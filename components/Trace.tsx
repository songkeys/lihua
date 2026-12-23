import { Text, View } from "nsh";
import { t } from "nsh/i18n";
import { revert } from "../src/mail";
import type { Activity } from "../src/native";
import { ago } from "../src/text";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";

/** What files or changes a conversation. Notes and drafts already show where they are. */
const told = ["done", "inbox", "later", "spam", "trash", "mute", "unmute", "pin", "unpin", "unsubscribe"] as const;
type Step = Activity & { verb: (typeof told)[number] };

const isStep = (item: Activity): item is Step => item.agent !== null && told.some((verb) => verb === item.verb);

/** What agents did to a conversation, under it, with the way back. */
export function Trace(props: { activity: Activity[] }) {
  const steps = () => props.activity.filter(isStep).slice(0, 5).reverse();
  return (
    <If when={steps().length}>
      <View class="border-t border-border pt-3">
        <Each of={steps()} key={(step) => step.id}>
          {(step) => (
            <View class={`h-7 flex-row items-center gap-1.5 ${step().undone ? "opacity-55" : ""}`}>
              <Icon name="bot" class="size-3.5 tint-agent" />
              <Text class="text-xs font-medium text-agent">{step().agent}</Text>
              <Text class="text-xs text-foreground/85">{t(`act.${step().verb}`)}</Text>
              <Text class="min-w-0 flex-1 truncate text-xs text-faint">{step().reason ?? ""}</Text>
              <Text class="text-xs text-faint">{ago(step().at)}</Text>
              <If
                when={step().undoable && !step().undone}
                else={
                  <If when={step().undone}>
                    <Text class="text-xs text-faint">{t("activity.undone")}</Text>
                  </If>
                }
              >
                <Button small kind="quiet" label={t("undo")} onPress={() => revert(step().id)} class="-mr-2" />
              </If>
            </View>
          )}
        </Each>
      </View>
    </If>
  );
}
