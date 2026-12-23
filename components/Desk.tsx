import { Text, View } from "nsh";
import { t } from "nsh/i18n";
import { conversation, counts, page, query, rows } from "../src/mail";
import { Key } from "../ui/Key";

/** The reader with nothing open. */
export function Desk() {
  const clear = () => page() === "inbox" && query() === null && rows().length === 0;
  return (
    <View class="flex-1" desktop={{ windowDrag: true }}>
      <View class="flex-1 items-center justify-center gap-3 px-10">
        <If
          when={clear()}
          else={
            <>
              <Text class="font-letter text-xl font-medium text-muted-foreground">
                {t("desk.unread", { count: counts().unread })}
              </Text>
              <View class="flex-row items-center gap-4 pt-1">
                <Hint keys="j" label={t("desk.next")} />
                <Hint keys="e" label={t("act.done")} />
                <Hint keys="h" label={t("act.later")} />
                <Hint keys="mod+k" label={t("palette")} />
              </View>
            </>
          }
        >
          <Text class="font-letter text-xl font-medium text-muted-foreground">{t("desk.clear")}</Text>
        </If>
      </View>
    </View>
  );
}

const Hint = (props: { keys: string; label: string }) => (
  <View class="flex-row items-center gap-1.5">
    <Key shortcut={props.keys} />
    <Text class="text-xs text-faint">{props.label}</Text>
  </View>
);
