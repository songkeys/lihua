import { computed, effect, keymap, List, type ListRef, signal, Text, untracked, View } from "nsh";
import { Input } from "nsh/base";
import { t } from "nsh/i18n";
import { compose } from "../src/letters";
import {
  FOLD,
  machinesOpen,
  more,
  move,
  page,
  query,
  reaches,
  type Row,
  rows,
  search,
  selected,
  toggleMachines,
} from "../src/mail";
import { fullDay } from "../src/text";
import { IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { ActivityList } from "./ActivityList";
import { DraftRow, FoldRow, Label, MachineRow, ThreadRow } from "./rows";
import { Waiting } from "./Waiting";

const FADE = { start: 10, end: 24 };
/** How much of the list the fold covers while it waits at the bottom. */
const BAR = 60;

export function ThreadList() {
  let list!: ListRef;
  /** The first and the last row in full view. */
  let first = 0;
  const last = signal(Infinity);
  const foldAt = () => rows().findIndex((row) => row.id === FOLD);
  /** While people's letters go on below the edge, the fold waits there. */
  const waiting = computed(() => (foldAt() > last() ? (rows()[foldAt()] as Of<"fold">) : null));
  // The keys walk past the edge of what is in full view, and the list follows.
  effect(() => {
    const id = selected();
    untracked(() => {
      const index = rows().findIndex((row) => row.id === id);
      const bar = waiting() && id !== FOLD ? BAR : 0;
      if (index === 0) list?.scrollToOffset({ offset: 0, animated: true });
      else if (index > 0 && index < first) list?.scrollToIndex({ index, viewOffset: FADE.start, animated: true });
      else if (index > last() - (bar ? 1 : 0)) {
        list?.scrollToIndex({ index, viewPosition: 1, viewOffset: -FADE.end - bar, animated: true });
      }
    });
  });
  // The fold opens below what is in view, so it moves up to show what was in it.
  const showMachines = () => {
    const index = untracked(foldAt);
    if (index >= 0) list?.scrollToIndex({ index, viewPosition: 0.1, animated: true });
  };
  effect(() => {
    if (machinesOpen()) showMachines();
  });
  return (
    <View class="w-[372px] shrink-0 border-r border-border bg-list">
      <Header />
      <If when={page() !== "activity" || query() !== null} else={<ActivityList />}>
        <List
          ref={list}
          each={rows()}
          keyExtractor={(row) => row.id}
          estimatedItemSize={76}
          contentClass="px-2 pt-1 pb-4"
          fadingEdgeLength={FADE}
          viewabilityConfig={{ itemVisibleThreshold: 1 }}
          onViewableItemsChange={({ viewableItems }) => {
            first = viewableItems[0]?.index ?? 0;
            last.set(viewableItems.at(-1)?.index ?? Infinity);
          }}
          class="flex-1"
          header={<Waiting />}
          empty={<Empty />}
          footer={<Reach />}
          onLoadMore={more}
          accessibilityLabel={t(`page.${page()}`)}
        >
          {(row) => <Item row={row()} />}
        </List>
        <If when={waiting()}>
          {(fold) => (
            <View class="absolute inset-x-0 bottom-0">
              <View class="pointer-events-none h-6 bg-linear-to-t from-list to-list/0" />
              <View class="border-t border-border bg-list px-2 py-1">
                <FoldRow
                  threads={fold().threads}
                  onPress={() => (machinesOpen() ? showMachines() : toggleMachines())}
                />
              </View>
            </View>
          )}
        </If>
      </If>
    </View>
  );
}

function Header() {
  return (
    <If when={query() !== null} else={<Title />}>
      <SearchField />
    </If>
  );
}

const Title = () => (
  <View class="h-[52px] shrink-0 flex-row items-center gap-1 pr-2.5 pl-5" desktop={{ windowDrag: true }}>
    <Text class="flex-1 font-letter text-xl font-semibold text-foreground">{t(`page.${page()}`)}</Text>
    <IconButton icon="search" label={t("search")} shortcut="/" onPress={() => search("")} />
    <IconButton icon="square-pen" label={t("compose")} shortcut="mod+n" onPress={() => compose()} />
  </View>
);

function SearchField() {
  // The arrows walk the results while the user types.
  keymap.bind({ down: () => move(1), up: () => move(-1) }, { when: "always", repeat: true });
  return (
    <View class="h-[52px] shrink-0 justify-center px-3" desktop={{ windowDrag: true }}>
      <View class="h-8 flex-row items-center gap-2 rounded-[9px] border border-input bg-card pr-1 pl-2.5 focus-within:ring-2 focus-within:ring-ring">
        <Icon name="search" class="size-3.5 tint-faint" />
        <Input
          autoFocus
          value={query() ?? ""}
          onChange={(e) => search(e.value)}
          accessibilityLabel={t("search")}
          placeholder={t("search.placeholder")}
          class="h-full flex-1 text-sm text-foreground placeholder:text-faint"
        />
        <IconButton small icon="x" label={t("close")} shortcut="escape" onPress={() => search(null)} />
      </View>
    </View>
  );
}

type Of<T extends Row["type"]> = Extract<Row, { type: T }>;

/** Cells are used again for other rows, so what a cell shows follows the type of its row. */
function Item(props: { row: Row }) {
  const type = computed(() => props.row.type);
  // A branch on its way out still reads the last row it was for.
  const row = <T extends Row["type"]>(type: T) =>
    computed<Of<T>>((before) => (props.row.type === type ? (props.row as Of<T>) : before!));
  const cell = () => {
    switch (type()) {
      case "label": {
        const label = row("label");
        return <Label text={label().text} />;
      }
      case "fold": {
        const fold = row("fold");
        return (
          <View class="pt-2">
            <FoldRow threads={fold().threads} />
          </View>
        );
      }
      case "draft": {
        const draft = row("draft");
        return <DraftRow draft={draft().draft} />;
      }
      case "machine": {
        const machine = row("machine");
        return <MachineRow thread={machine().thread} at={machine().at} />;
      }
      case "thread": {
        const thread = row("thread");
        return <ThreadRow thread={thread().thread} at={thread().at} />;
      }
    }
  };
  return <View>{cell()}</View>;
}

/** What was looked through may not be all there is yet. */
const Reach = () => (
  <If when={query() ? reaches() : null}>
    {(at) => <Text class="px-6 pt-6 text-center text-xs text-faint">{t("search.reach", { day: fullDay(at()) })}</Text>}
  </If>
);

/** A page with nothing on it says so once, quietly. */
const Empty = () => (
  <Text class="px-6 pt-24 text-center text-sm text-faint">
    {query() === null ? t(`empty.${page()}`) : query() ? t("empty.search") : t("search.hint")}
  </Text>
);
