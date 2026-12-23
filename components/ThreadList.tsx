import { effect, List, type ListRef, Text, untracked, View } from "nsh";
import { t } from "nsh/i18n";
import { more, page, query, type Row, rows, selected, waiting } from "../src/mail";
import { IconButton } from "../ui/Button";
import { DraftRow, FoldRow, Label, MachineRow, ThreadRow } from "./rows";
import { Waiting } from "./Waiting";

export function ThreadList() {
  let list!: ListRef;
  // The keys walk past the edge of what is visible, and the list follows.
  effect(() => {
    const id = selected();
    if (!id) return;
    const index = untracked(rows).findIndex((row) => row.id === id);
    if (index >= 0) list?.scrollToIndex({ index, animated: true });
  });
  return (
    <View class="w-[372px] shrink-0 border-r border-border bg-list">
      <Header />
      <List
        ref={list}
        each={rows()}
        keyExtractor={(row) => row.id}
        estimatedItemSize={76}
        contentClass="px-2 pt-1 pb-4"
        fadingEdgeLength={{ start: 10, end: 24 }}
        class="flex-1"
        header={<Waiting />}
        onLoadMore={more}
        accessibilityLabel={t(`page.${page()}`)}
      >
        {(row) => <Item row={row} />}
      </List>
    </View>
  );
}

function Header() {
  return (
    <View class="h-[52px] shrink-0 flex-row items-center gap-1 pr-2.5 pl-5" desktop={{ windowDrag: true }}>
      <Text class="flex-1 font-letter text-xl font-semibold text-foreground">{t(`page.${page()}`)}</Text>
      <IconButton icon="search" label={t("search")} shortcut="/" />
      <IconButton icon="square-pen" label={t("compose")} shortcut="mod+n" />
    </View>
  );
}

function Item(props: { row: () => Row }) {
  // A row keeps its type for as long as it keeps its id.
  const row = props.row;
  switch (untracked(row).type) {
    case "label":
      return <Label text={(row() as Extract<Row, { type: "label" }>).text} />;
    case "fold":
      return <FoldRow threads={(row() as Extract<Row, { type: "fold" }>).threads} />;
    case "draft":
      return <DraftRow draft={(row() as Extract<Row, { type: "draft" }>).draft} />;
    case "machine":
      return <MachineRow thread={(row() as Extract<Row, { type: "machine" }>).thread} />;
    default:
      return <ThreadRow thread={(row() as Extract<Row, { type: "thread" }>).thread} />;
  }
}
