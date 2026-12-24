import { Image, Text, View } from "nsh";
import { t } from "nsh/i18n";
import lihua from "../assets/lihua.svg";
import { activity, counts, page, query, rows, sweep, unfinished } from "../src/mail";
import { daysAgo, moment } from "../src/text";
import { Button } from "../ui/Button";
import { Key } from "../ui/Key";

/** How many old letters make an inbox that is not worked through one by one. */
const BACKLOG = 20;

/** How many letters agents had in their hands today. */
const handled = () =>
  new Set(
    activity()
      .filter((item) => !item.undone && daysAgo(item.at) === 0)
      .map((item) => item.threadId),
  ).size;

/** When the first of the letters put off comes back, unless all are kept for someday. */
const back = () => rows().flatMap((row) => ("thread" in row ? [row.thread.laterUntil] : []))[0];

/** The reader with nothing open: what is left to do and the keys that do it, or nobody's hurry at all. */
export function Desk() {
  const clear = () => page() === "inbox" && query() === null && rows().length === 0;
  // Only what is still to be dealt with is worked through one by one, not what was looked for.
  const worked = () => query() === null && rows().length > 0 && ["inbox", "later", "screener"].includes(page());
  const left = () => {
    if (query() !== null) return "";
    const say = (key: "strangers" | "agents" | "drafts" | "unread" | "left", count: number) =>
      count ? t(`desk.${key}`, { count }) : "";
    switch (page()) {
      case "screener":
        return say("strangers", counts().screener);
      case "activity":
        return say("agents", handled());
      case "drafts":
        return say("drafts", unfinished().length);
      case "inbox":
        return say("unread", counts().unread) || say("left", counts().inbox);
      case "later":
        return back() ? t("desk.back", { time: moment(back()!, true) }) : "";
      default:
        return "";
    }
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
            {/* Good paper has a watermark. */}
            <If when={!left() && !worked()}>
              <Image src={lihua} class="h-[93px] w-[96px] opacity-[0.07] grayscale" accessibilityElementsHidden />
            </If>
            <If when={page() === "inbox" && query() === null && counts().old >= BACKLOG}>
              <View class="mt-10 max-w-[340px] items-center gap-1">
                <Text class="text-center text-sm text-muted-foreground">{t("desk.old", { count: counts().old })}</Text>
                <Text class="text-center text-xs text-faint">{t("desk.old.note")}</Text>
                <Button small icon="check" label={t("desk.old.done")} onPress={() => sweep("old")} class="mt-3" />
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
