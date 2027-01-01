import { announce, computed, effect, List, type ListRef, signal, Text, untracked, View } from "nsh";
import { t } from "nsh/i18n";
import { desk, TOP } from "../src/desk";
import { isUp } from "../src/letters";
import {
  beyond,
  counts,
  filling,
  filters,
  found,
  home,
  inside,
  inView,
  isAt,
  isTopmost,
  known,
  lookElsewhere,
  matches,
  more,
  pageName,
  query,
  type Row,
  rows,
  still,
  sweep,
  wanted,
  whole,
} from "../src/mail";
import { fullDay, listed, many, spaced } from "../src/text";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import { saying } from "../ui/Toast";
import { DraftRow, Label, More, ThreadRow } from "./rows";
import { Filters, MatchRow, Nothing, OfferRow, Operators } from "./Search";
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
  // The keys walk past the edge of what is in full view, and the list follows. It always shows the row they come to next
  // as well, either way. Under the pointer it lies still.
  effect(() => {
    const id = lit();
    untracked(() => {
      const index = rows().findIndex((row) => row.id === id);
      if (index < 0 || still) return;
      const stops = rows().flatMap(({ type }, at) => (type === "label" ? [] : [at]));
      const above = stops.findLast((at) => at < index) ?? 0;
      const below = stops.find((at) => at > index) ?? index;
      const animated = true;
      if (above < first && isTopmost(above)) list?.scrollToOffset({ offset: 0, animated });
      else if (above < first) list?.scrollToIndex({ index: above, viewOffset: FADE.start, animated });
      else if (below > last()) list?.scrollToIndex({ index: below, viewPosition: 1, viewOffset: -FADE.end, animated });
    });
  });
  /** What was looked for, as long as it is shown, and how much there is. */
  const sought = computed(() => (inside() ? query()?.trim() : found() && `${found()!.by.text} ${found()!.by.deleted}`));
  const count = computed(() => (inside() ? matches() : [...(found()?.best ?? []), ...(found()?.threads ?? [])]).length);
  // What was found is looked through from the top.
  effect(() => {
    if (sought()) untracked(() => list?.scrollToOffset({ offset: 0, animated: false }));
  });
  effect(() => {
    if (!sought()) return;
    announce(count() ? t(inside() ? "find.count" : "count.search", { count: count() }) : t("empty.search"));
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
        estimatedItemSize={72}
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
          <View class="flex-row flex-wrap items-center border-t border-border pt-1.5 pb-2.5 pl-3.5">
            <Icon name="chevron-down" class="absolute top-[14px] left-1 size-3" />
            <Each of={below()} key={(row) => row.id}>
              {(row) => (
                <View
                  role="button"
                  accessibilityLabel={`${row().text} ${row().count}`}
                  onPress={() => list.scrollToIndex({ index: row().index, viewOffset: 4, animated: true })}
                  class={`min-h-7 flex-row items-center gap-1 rounded-full px-1.5 transition-colors duration-120 hover:bg-glass-hover active:bg-glass ${focus}`}
                >
                  <Text class="text-xs font-medium text-muted-foreground">{row().text}</Text>
                  <Text class="text-xs text-aside">{row().count}</Text>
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

/** Whether a row is what the keys are at: something offered, a place in the open letter, or a letter that lies open. */
export const isLit = (row: Row) => {
  if (row.type === "offer") return isAt(row.offer);
  if (row.type === "match") return isAt(row.match);
  return (row.type === "thread" || row.type === "draft") && isUp(row);
};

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
        class={`mt-1 ml-2.5 min-h-9 flex-row items-center gap-1.5 self-start rounded-[12px] px-2.5 transition-colors duration-120 hover:bg-glass-hover active:bg-glass ${focus}`}
      >
        <Text class="min-w-0 shrink text-small font-medium text-primary">{label()}</Text>
      </View>
    </If>
  );
};

/** What is missing at the end of Spam and Deleted. */
const Beyond = () => (
  <If when={beyond()}>
    {(count) => (
      <Text class="pt-3 pr-2 pl-5 text-xs text-aside">{t("desk.beyond", { count: count().toLocaleString() })}</Text>
    )}
  </If>
);

/** From this many old letters on it is worth offering to clear them in one go. */
const OLD = 10;

/** That what was looked through is not all there is yet: how far back that goes, and in which mailbox if not in all. */
const reach = () => {
  const day = fullDay(Math.max(...filling().map(({ reaches }) => reaches!)));
  const names = listed(filling().map(({ label }) => label));
  return inView().length > 1 ? spaced(t("search.reach.in", { names, day })) : t("search.reach", { day });
};

/** What stands at the end of the list. */
export const Rest = () => (
  <View class="pr-2">
    <If when={query() === "" && !filters().length}>
      <Operators />
    </If>
    <Nothing />
    <If when={whole()}>
      <Elsewhere />
      <Beyond />
    </If>
    <If when={wanted() && filling().length}>
      <Text class="pt-3 pr-2 pl-5 text-xs text-aside">{reach()}</Text>
    </If>
    <If when={home() && counts().old >= OLD}>
      <View
        role="button"
        accessibilityLabel={`${t("desk.old", { count: counts().old })}　${t("desk.old.done")}`}
        onPress={() => sweep("old")}
        class={`mt-3 min-h-10 flex-row items-center gap-2 rounded-[12px] pr-3 pl-5 transition-colors duration-120 hover:bg-glass-hover active:bg-glass ${focus}`}
      >
        <Text class="min-w-0 flex-1 text-small text-muted-foreground">{t("desk.old", { count: counts().old })}</Text>
        <Icon name="check" class="size-3 tint-done" />
        <Text class="text-small text-muted-foreground">{t("desk.old.done")}</Text>
      </View>
    </If>
  </View>
);

type Of<T extends Row["type"]> = Extract<Row, { type: T }>;

/** Cells are used again for other rows, so what a cell shows follows the type of its row. */
export function Item(props: { row: Row }) {
  const as = <T extends Row["type"]>(type: T) => (props.row.type === type ? (props.row as Of<T>) : null);
  return (
    <View class="pr-2 pb-px">
      <If when={as("label")}>
        {(label) => <Label text={label().text} sweeps={label().sweeps} count={label().count} at={label().at} />}
      </If>
      <If when={as("more")}>{(more) => <More part={more().part} count={more().count} />}</If>
      <If when={as("draft")}>{(draft) => <DraftRow row={draft()} />}</If>
      <If when={as("thread")}>{(thread) => <ThreadRow thread={thread().thread} at={thread().at} />}</If>
      <If when={as("offer")}>{(offer) => <OfferRow offer={offer().offer} />}</If>
      <If when={as("match")}>{(match) => <MatchRow match={match().match} />}</If>
    </View>
  );
}
