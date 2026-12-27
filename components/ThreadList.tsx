import { announce, computed, effect, List, type ListRef, signal, Text, untracked, View } from "nsh";
import { t } from "nsh/i18n";
import { desk, TOP } from "../src/desk";
import { isUp } from "../src/letters";
import {
  beyond,
  counts,
  filters,
  found,
  home,
  isAt,
  known,
  lookElsewhere,
  more,
  pageName,
  query,
  reaches,
  type Row,
  rows,
  sweep,
  wanted,
  whole,
} from "../src/mail";
import { fullDay, many } from "../src/text";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import { saying } from "../ui/Toast";
import { DraftRow, Label, More, ThreadRow } from "./rows";
import { Filters, Nothing, OfferRow, Operators } from "./Search";
import { Status } from "./Status";

const FADE = { start: 10, end: 28 };

/** The letters there are on a page, or what was found, beside the one that is open. */
export function ThreadList() {
  let list!: ListRef;
  /** The first and the last row in full view. */
  let first = 0;
  const last = signal(Infinity);
  /** The one that is lit. Its row is another one after every change, and then the list has to stay where it is. */
  const lit = computed(() => rows().find(isLit)?.id);
  // The keys walk past the edge of what is in full view, and the list follows.
  effect(() => {
    const id = lit();
    untracked(() => {
      const index = rows().findIndex((row) => row.id === id);
      if (index < 0) return;
      // The first one, over which there are only headings.
      const topmost = rows()
        .slice(0, index)
        .every(({ type }) => type === "label");
      if (topmost) list?.scrollToOffset({ offset: 0, animated: true });
      else if (index < first) list?.scrollToIndex({ index, viewOffset: FADE.start, animated: true });
      else if (index > last()) list?.scrollToIndex({ index, viewPosition: 1, viewOffset: -FADE.end, animated: true });
    });
  });
  /** What was looked for, as long as it is shown, and how much there is. */
  const sought = computed(() => found() && `${found()!.by.text} ${found()!.by.deleted}`);
  const count = computed(() => (found() ? found()!.best.length + found()!.threads.length : 0));
  // What was found is looked through from the top.
  effect(() => {
    if (sought()) untracked(() => list?.scrollToOffset({ offset: 0, animated: false }));
  });
  effect(() => {
    if (sought()) announce(count() ? t("count.search", { count: count() }) : t("empty.search"));
  });
  /** The parts of the inbox that are further down than one sees. */
  const below = () => {
    const at = last();
    return rows().flatMap((row, index) => (row.type === "label" && row.count && index > at ? [{ ...row, index }] : []));
  };
  return (
    <View class="absolute bottom-0" style={{ top: TOP, left: desk().list.left, width: desk().list.width }}>
      <If when={query() !== null}>
        <Filters />
      </If>
      <List
        ref={list}
        each={rows()}
        keyExtractor={(row) => (row.type === "thread" ? known(row.thread) : row.id)}
        estimatedItemSize={58}
        contentClass="pt-1 pb-8"
        fadingEdgeLength={FADE}
        viewabilityConfig={{ itemVisibleThreshold: 1 }}
        onViewableItemsChange={({ viewableItems }) => {
          first = viewableItems[0]?.index ?? 0;
          last.set(viewableItems.at(-1)?.index ?? Infinity);
        }}
        class="flex-1"
        footer={<Rest />}
        onLoadMore={more}
        accessibilityLabel={query() === null ? pageName() : t("search")}
      >
        {(row) => <Item row={row()} />}
      </List>
      {/* What is said meanwhile takes its place. */}
      <View
        class={`shrink-0 transition-opacity duration-160 ${saying() ? "pointer-events-none opacity-0" : ""}`}
        disabled={saying()}
        accessibilityElementsHidden={saying()}
      >
        <If when={home() && below().length}>
          <View class="flex-row flex-wrap items-center border-t border-border pt-1.5 pb-2.5 pl-5">
            <Icon name="chevron-down" class="absolute top-[14px] left-2 size-3" />
            <Each of={below()} key={(row) => row.id}>
              {(row) => (
                <View
                  role="button"
                  accessibilityLabel={`${row().text} ${row().count}`}
                  onPress={() => list.scrollToIndex({ index: row().index, viewOffset: 4, animated: true })}
                  class={`h-7 flex-row items-center gap-1.5 rounded-full px-2 transition-colors duration-120 hover:bg-glass-hover active:bg-glass ${focus}`}
                >
                  <Text class="text-xs font-medium text-muted-foreground">{row().text}</Text>
                  <Text class="text-xs text-faint">{row().count}</Text>
                </View>
              )}
            </Each>
          </View>
        </If>
        <Status />
      </View>
    </View>
  );
}

/** Whether a row is what the keys are at: something offered, or the letter that lies open. */
const isLit = (row: Row) =>
  row.type === "offer" ? isAt(row.offer) : "at" in row || "draft" in row ? isUp(row) : false;

/** The way from what was found to what lies in Spam and Deleted, which a search leaves out at first, and back. */
const Elsewhere = () => {
  const label = () => {
    const { elsewhere, by } = found()!;
    return t(by.deleted ? "search.others" : "search.deleted", { count: many(elsewhere) });
  };
  return (
    <If when={found()?.elsewhere}>
      <View
        role="button"
        accessibilityLabel={label()}
        onPress={lookElsewhere}
        class={`mt-1 min-h-9 flex-row items-center gap-1.5 self-start rounded-[12px] px-2.5 transition-colors duration-120 hover:bg-glass-hover active:bg-glass ${focus}`}
      >
        <Text class="min-w-0 shrink text-[13px]/[18px] font-medium text-primary">{label()}</Text>
      </View>
    </If>
  );
};

/** What is missing at the end of Spam and Deleted. */
const Beyond = () => (
  <If when={beyond()}>
    {(count) => (
      <Text class="px-2.5 pt-3 text-xs text-faint">{t("desk.beyond", { count: count().toLocaleString() })}</Text>
    )}
  </If>
);

/** From this many old letters on it is worth offering to clear them in one go. */
const OLD = 10;

/** What stands at the end of the list. */
const Rest = () => (
  <View class="pr-2">
    <If when={query() === "" && !filters().length}>
      <Operators />
    </If>
    <Nothing />
    <If when={whole()}>
      <Elsewhere />
      <Beyond />
    </If>
    {/* What was looked through may not be all there is yet. */}
    <If when={wanted() ? reaches() : null}>
      {(at) => <Text class="px-2.5 pt-3 text-xs text-faint">{t("search.reach", { day: fullDay(at()) })}</Text>}
    </If>
    <If when={home() && counts().old >= OLD}>
      <View
        role="button"
        accessibilityLabel={`${t("desk.old", { count: counts().old })}　${t("desk.old.done")}`}
        onPress={() => sweep("old")}
        class={`mt-3 min-h-10 flex-row items-center gap-2 rounded-[12px] px-2.5 transition-colors duration-120 hover:bg-glass-hover active:bg-glass ${focus}`}
      >
        <Text class="min-w-0 flex-1 text-[13px]/[18px] text-muted-foreground">
          {t("desk.old", { count: counts().old })}
        </Text>
        <Icon name="check" class="size-3 tint-done" />
        <Text class="text-[13px]/[18px] text-muted-foreground">{t("desk.old.done")}</Text>
      </View>
    </If>
  </View>
);

type Of<T extends Row["type"]> = Extract<Row, { type: T }>;

/**
 * Cells are used again for other rows, so what a cell shows follows the type of its row. What it showed for another type
 * stays in it out of sight: if it were taken out, it would be seen to fade where the new row is.
 */
function Item(props: { row: Row }) {
  const type = computed(() => props.row.type);
  const types = computed<Row["type"][]>((before = []) => (before.includes(type()) ? before : [...before, type()]));
  /** What is out of sight still reads the last row it was for. */
  const row = <T extends Row["type"]>(type: T) =>
    computed<Of<T>>((before) => (props.row.type === type ? (props.row as Of<T>) : before!));
  const cell = (type: Row["type"]) => {
    switch (type) {
      case "label": {
        const label = row("label");
        return <Label text={label().text} sweeps={label().sweeps} count={label().count} />;
      }
      case "more": {
        const more = row("more");
        return <More part={more().part} count={more().count} />;
      }
      case "draft": {
        const draft = row("draft");
        return <DraftRow row={draft()} />;
      }
      case "thread": {
        const thread = row("thread");
        return <ThreadRow thread={thread().thread} at={thread().at} />;
      }
      case "offer": {
        const offer = row("offer");
        return <OfferRow offer={offer().offer} />;
      }
    }
  };
  return (
    <View class="pr-2 pb-px">
      <Each of={types()} key={(one) => one}>
        {(one) => (
          <View class={one() === type() ? "" : "hidden"} accessibilityElementsHidden={one() !== type()}>
            {cell(untracked(one))}
          </View>
        )}
      </Each>
    </View>
  );
}
