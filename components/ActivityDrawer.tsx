import { Scroll, Text, View } from "nsh";
import { t } from "nsh/i18n";
import { activity, select, undo } from "../src/mail";
import type { Activity, Verb } from "../src/native";
import { ago } from "../src/text";
import { activityOpen } from "../src/windows";
import { Button, IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";

type Batch = { id: string; items: Activity[] };

/** One command of an agent is one batch, however many letters it touched. */
function batches(items: Activity[]): Batch[] {
  const out: Batch[] = [];
  for (const item of items) {
    const last = out.at(-1);
    if (last?.id === item.batch) last.items.push(item);
    else out.push({ id: item.batch, items: [item] });
  }
  return out;
}

const SHOWN = 4;

/** What agents did, newest first, each with a way back. */
export function ActivityDrawer() {
  return (
    <If when={activityOpen()}>
      <View class="w-[340px] shrink-0 border-l border-border bg-list" role="group" accessibilityLabel={t("activity")}>
        <View class="h-[52px] shrink-0 flex-row items-center pr-2.5 pl-5" desktop={{ windowDrag: true }}>
          <Text class="flex-1 font-letter text-xl font-semibold text-foreground">{t("activity")}</Text>
          <IconButton icon="x" label={t("close")} shortcut="a" onPress={() => activityOpen.set(false)} />
        </View>
        <Scroll class="flex-1" contentClass="px-5 pb-6" fadingEdgeLength={{ start: 10, end: 24 }}>
          <Each
            of={batches(activity())}
            key={(batch) => batch.id}
          >
            {(batch, index) => <BatchView batch={batch()} first={index() === 0} />}
          </Each>
          <If when={!activity().length}>
            <View class="items-center gap-2 px-4 pt-24">
              <Icon name="bot" class="size-6 tint-faint" />
              <Text class="text-center text-sm text-faint">{t("activity.empty")}</Text>
            </View>
          </If>
        </Scroll>
      </View>
    </If>
  );
}

function BatchView(props: { batch: Batch; first: boolean }) {
  const items = () => props.batch.items;
  const head = () => items()[0];
  const undoable = () => items().some((item) => item.undoable && !item.undone);
  const undone = () => items().every((item) => item.undone || !item.undoable) && items().some((item) => item.undone);
  const verbs = () => {
    const count = new Map<Verb, number>();
    for (const { verb } of items()) count.set(verb, (count.get(verb) ?? 0) + 1);
    return [...count].map(([verb, n]) => t(`did.${verb}`, { count: n })).join(", ");
  };
  return (
    <View class={`gap-2 py-4 ${props.first ? "" : "border-t border-border"} ${undone() ? "opacity-55" : ""}`}>
      <View class="flex-row items-center gap-1.5">
        <Icon name="bot" class="size-3.5 tint-agent" />
        <Text class="text-xs font-medium text-agent">{head().agent}</Text>
        <Text class="flex-1 text-xs text-faint">{ago(head().at)}</Text>
        <If when={undoable()} else={<If when={undone()}><Text class="text-xs text-faint">{t("activity.undone")}</Text></If>}>
          <Button small kind="quiet" label={t("undo")} onPress={() => undo(props.batch.id)} class="-my-1 -mr-2" />
        </If>
      </View>
      <Text class="text-sm font-medium text-foreground">{verbs()}</Text>
      <If when={head().reason}>
        <Text class="text-sm text-muted-foreground">{head().reason}</Text>
      </If>
      <View class="-mx-2">
        <Each of={items().slice(0, SHOWN)} key={(item) => item.id}>
          {(item) => (
            <View
              role="button"
              accessibilityLabel={item().subject}
              disabled={!item().threadId}
              onPress={() => select(item().threadId)}
              class="h-7 flex-row items-center gap-2 rounded-[7px] px-2 hover:bg-hover active:bg-press"
            >
              <Text class="max-w-28 shrink-0 truncate text-xs text-foreground/85">{item().who}</Text>
              <Text class="flex-1 truncate text-xs text-faint">{item().subject}</Text>
            </View>
          )}
        </Each>
        <If when={items().length > SHOWN}>
          <Text class="px-2 pt-1 text-xs text-faint">{t("activity.more", { count: items().length - SHOWN })}</Text>
        </If>
      </View>
    </View>
  );
}
