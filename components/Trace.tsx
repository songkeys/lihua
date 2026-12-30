import { Text, View } from "nsh";
import { t } from "nsh/i18n";
import { revert } from "../src/mail";
import type { Activity } from "../src/native";
import { ago, assistant, spaced } from "../src/text";
import { Button } from "../ui/Button";
import { oneLine } from "../ui/line";

/** What files or changes a conversation. Notes and drafts already show where they are. */
const told = [
  "done",
  "inbox",
  "later",
  "file",
  "unfile",
  "spam",
  "trash",
  "mute",
  "unmute",
  "pin",
  "unpin",
  "unsubscribe",
] as const;
type Step = Activity & { verb: (typeof told)[number] };

const isStep = (item: Activity): item is Step => item.agent !== null && told.some((verb) => verb === item.verb);

/** What was done, in the words of whoever did it. */
const said = ({ verb, who, folder }: Step) =>
  spaced(
    verb === "unsubscribe"
      ? t("activity.did.unsubscribe", { name: who })
      : t(`activity.did.${verb}`, { what: t("activity.letter.one"), folder: `“${folder}”` }),
  );

/** What agents did to a conversation, under it, with the way back. */
export function Trace(props: { activity: Activity[] }) {
  const steps = () => props.activity.filter(isStep).slice(0, 5).reverse();
  return (
    <If when={steps().length}>
      <View class="mt-6 border-t border-border pt-3">
        <Each of={steps()} key={(step) => step.id}>
          {(step) => (
            <View class="min-h-7 flex-row items-center gap-1.5">
              <Text class={`text-xs font-medium ${step().undone ? "text-muted-foreground" : "text-foreground"}`}>
                {assistant(step().agent)}
              </Text>
              <Text class="text-xs text-muted-foreground">{said(step())}</Text>
              <Text class={`min-w-0 flex-1 text-xs text-faint ${oneLine}`}>{step().reason ?? ""}</Text>
              <Text class="text-xs text-faint">{ago(step().at)}</Text>
              <If
                when={step().undoable && !step().undone}
                else={
                  <If when={step().undone}>
                    <Text class="text-xs text-faint">{t("activity.undone")}</Text>
                  </If>
                }
              >
                <Button small kind="quiet" label={t("undo")} onPress={() => revert([step().id])} class="-mr-2" />
              </If>
            </View>
          )}
        </Each>
      </View>
    </If>
  );
}
