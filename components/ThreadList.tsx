import { computed, effect, keymap, List, type ListRef, Text, untracked, View } from "nsh";
import { Input } from "nsh/base";
import { t } from "nsh/i18n";
import { compose } from "../src/letters";
import { FOLD, machinesOpen, more, move, page, query, type Row, rows, search, selected } from "../src/mail";
import { IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { ActivityList } from "./ActivityList";
import { DraftRow, FoldRow, Label, MachineRow, ThreadRow } from "./rows";
import { Waiting } from "./Waiting";

const FADE = { start: 10, end: 24 };

export function ThreadList() {
  let list!: ListRef;
  let first = 0;
  let last = Infinity;
  // The keys walk past the edge of what is in full view, and the list follows.
  effect(() => {
    const id = selected();
    const index = untracked(rows).findIndex((row) => row.id === id);
    if (index === 0) list?.scrollToOffset({ offset: 0, animated: true });
    else if (index > 0 && index < first) list?.scrollToIndex({ index, viewOffset: FADE.start, animated: true });
    else if (index > last) list?.scrollToIndex({ index, viewPosition: 1, viewOffset: -FADE.end, animated: true });
  });
  // The fold opens below what is in view, so it moves up to show what was in it.
  effect(() => {
    if (!machinesOpen()) return;
    const index = untracked(rows).findIndex((row) => row.id === FOLD);
    if (index >= 0) list?.scrollToIndex({ index, viewPosition: 0.4, animated: true });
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
            last = viewableItems.at(-1)?.index ?? Infinity;
          }}
          class="flex-1"
          header={<Waiting />}
          empty={<Empty />}
          onLoadMore={more}
          accessibilityLabel={t(`page.${page()}`)}
        >
          {(row) => <Item row={row()} />}
        </List>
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
        return <FoldRow threads={fold().threads} />;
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

/** A page with nothing on it says so once, quietly. */
const Empty = () => (
  <Text class="px-6 pt-24 text-center text-sm text-faint">
    {query() === null ? t(`empty.${page()}`) : query() ? t("empty.search") : t("search.hint")}
  </Text>
);
