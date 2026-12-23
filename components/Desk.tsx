import { Image, Text, View } from "nsh";
import { t } from "nsh/i18n";
import lihua from "../assets/lihua.svg";
import { counts, page, query, rows } from "../src/mail";
import { Key } from "../ui/Key";

/** The reader with nothing open: what is left to do and the keys that do it, or nobody's hurry at all. */
export function Desk() {
  const clear = () => page() === "inbox" && query() === null && rows().length === 0;
  // Letters being written and what agents did are not worked through one by one.
  const worked = () => page() !== "drafts" && page() !== "activity";
  const left = () => {
    if (query() !== null) return "";
    if (page() === "screener") return t("desk.strangers", { count: counts().screener });
    if (page() !== "inbox") return "";
    return counts().unread ? t("desk.unread", { count: counts().unread }) : t("desk.left", { count: counts().inbox });
  };
  return (
    <View class="flex-1 items-center justify-center" desktop={{ windowDrag: true }}>
      <If
        when={clear()}
        else={
          <View class="items-center gap-4">
            <If when={left()}>
              <Text class="font-letter text-xl font-medium text-muted-foreground">{left()}</Text>
            </If>
            <If when={worked()}>
              <View class="flex-row items-center gap-4">
                <Hint keys="j" label={t("desk.next")} />
                <If
                  when={page() === "screener"}
                  else={
                    <>
                      <Hint keys="e" label={t("act.done")} />
                      <Hint keys="h" label={t("act.later")} />
                    </>
                  }
                >
                  <Hint keys="y" label={t("screener.welcome")} />
                  <Hint keys="n" label={t("screener.block")} />
                </If>
                <Hint keys="mod+k" label={t("palette")} />
              </View>
            </If>
          </View>
        }
      >
        <View class="items-center gap-5">
          <Image src={lihua} class="h-[62px] w-[64px]" accessibilityElementsHidden />
          <Text class="font-letter text-xl font-medium text-muted-foreground">{t("desk.clear")}</Text>
        </View>
      </If>
    </View>
  );
}

const Hint = (props: { keys: string; label: string }) => (
  <View class="flex-row items-center gap-1.5">
    <Key shortcut={props.keys} />
    <Text class="text-xs text-faint">{props.label}</Text>
  </View>
);
