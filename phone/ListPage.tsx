import { computed, effect, List, type ListRef, Scroll, type ScrollRef, signal, Text, untracked, View } from "nsh";
import { NavPage } from "nsh/base";
import { t } from "nsh/i18n";
import { Cat } from "../components/Cat";
import { Daylight } from "../components/Daylight";
import { Headline, nothing } from "../components/Headline";
import { Told } from "../components/Log";
import { lying, paper } from "../components/Paper";
import { Filters } from "../components/Search";
import { Status } from "../components/Status";
import { isLit, Item, Rest } from "../components/ThreadList";
import { desk, EDGE, PUSH, sides, small, windowed } from "../src/desk";
import { placeAt } from "../src/later";
import {
  account,
  accountOf,
  choosing,
  clear,
  clears,
  fetchMail,
  isTopmost,
  known,
  mailbox,
  more,
  page,
  pageName,
  pickAll,
  picks,
  query,
  rows,
  still,
} from "../src/mail";
import { folderItems } from "../src/menus";
import { Icon } from "../ui/Icon";
import { MenuButton } from "../ui/Menu";
import { topped } from "./nav";

/** What assistants did has a page as letters have. */
const told = () => page() === "activity" && query() === null;

/** The letters there are on a page, or what was found, over all of the window. */
export function ListPage() {
  return (
    <NavPage headerVisible={false}>
      <Daylight at={{ x: desk().width / 2, y: 0.36 * desk().height }} clear={mailbox() !== null && nothing()}>
        <Cat at={{ x: desk().nap, y: desk().rest }} size={desk().cat} seen={nothing()} whole />
        <If when={told()} else={<Letters sides={sides()} />}>
          <Note />
        </If>
        <Headline />
      </Daylight>
    </NavPage>
  );
}

/** The same on a tablet, beside the letter that is open. */
export const Pane = () => (
  <If
    when={told()}
    else={
      <View class="absolute inset-y-0" style={{ left: desk().list.left, width: desk().list.width }}>
        <Letters sides={{ paddingLeft: 0, paddingRight: 0 }} />
      </View>
    }
  >
    <Note />
  </If>
);

/** What there is on such a page lies between the clock and the dock, and goes on behind both. */
const between = () => ({
  fadingEdgeLength: { start: desk().list.top, end: desk().list.foot },
  scrollbarInset: { top: desk().list.top, bottom: desk().list.foot },
});

function Note() {
  let scroll!: ScrollRef;
  effect(() => {
    if (topped()) scroll.scrollTo({ y: 0, animated: true });
  });
  return (
    <Scroll
      ref={scroll}
      class="absolute inset-0"
      contentStyle={{ ...(small() ? sides() : {}), paddingBottom: desk().list.foot + 12 }}
      {...between()}
    >
      <View class="w-full max-w-[700px] self-center">
        <View class="pl-1">
          <Head />
        </View>
        <View
          class={`mt-2 rounded-[8px] pt-1 pb-6 ${paper.white}`}
          style={{ marginHorizontal: EDGE, paddingHorizontal: desk().letter.margin, boxShadow: lying() }}
        >
          <Told />
        </View>
      </View>
    </Scroll>
  );
}

/** All of them, as far from both sides of the screen as they have to be. */
function Letters(props: { sides: ReturnType<typeof sides> }) {
  let list!: ListRef;
  effect(() => {
    if (topped()) list.scrollToOffset({ offset: 0, animated: true });
  });
  // Another page is seen from its top, and so is what was found.
  effect(() => {
    void [page(), pageName(), account(), query()];
    untracked(() => list.scrollToOffset({ offset: 0, animated: false }));
  });
  /** On a tablet the open letter lies beside the list, and its row stays in sight, whatever opened it. */
  const lit = computed(() => (small() ? undefined : rows().find(isLit)?.id));
  const show = async (id: string) => {
    const at = await placeAt(id)?.measure();
    const index = rows().findIndex((row) => row.id === id);
    if (index < 0) return;
    const {
      list: { top, foot },
      height,
    } = desk();
    const size = at?.bounds.size.height ?? 0;
    const first = at?.pagePosition.y ?? NaN;
    // Whoever goes by the keys sees the one they come to next as well.
    const room = still ? 0 : size;
    if (first - room >= top && first + size + room <= height - foot) return;
    if (isTopmost(index)) return list.scrollToOffset({ offset: 0, animated: true });
    const goal = first - room < top ? { viewOffset: top + room } : { viewPosition: 1, viewOffset: -foot - room };
    list.scrollToIndex({ index, animated: true, ...(at ? goal : { viewPosition: 0.5 }) });
  };
  effect(() => {
    const id = lit();
    if (id) void untracked(() => show(id));
  });
  const fetching = signal(false);
  const fetch = () => {
    fetching.set(true);
    fetchMail();
    setTimeout(() => fetching.set(false), 900);
  };
  return (
    <List
      ref={list}
      each={rows()}
      keyExtractor={(row) => (row.type === "thread" ? known(row.thread) : row.id)}
      estimatedItemSize={80}
      contentStyle={{
        paddingLeft: props.sides.paddingLeft + 4,
        paddingRight: props.sides.paddingRight,
        paddingBottom: desk().list.foot + 12,
      }}
      {...between()}
      keyboardDismissMode="on-drag"
      keyboardShouldPersistTaps="handled"
      class="absolute inset-0"
      header={<Head />}
      footer={<Rest />}
      refreshing={fetching()}
      onRefresh={mailbox() === "own" ? fetch : undefined}
      onLoadMore={more}
      accessibilityLabel={query() === null ? pageName() : t("search")}
    >
      {(row) => <Item row={row()} />}
    </List>
  );
}

/** Which page this is, or how many letters are picked, and under it what there is to know about the mailbox. */
function Head() {
  const only = () => accountOf(account() ?? "");
  const title = () => {
    if (choosing()) return t("several", { count: picks().length });
    if (query() !== null) return t("search");
    return page() === "activity" ? t("agents") : pageName();
  };
  return (
    <View class="pr-2" style={{ paddingTop: desk().list.top + (windowed() ? -6 : 6) }}>
      {/* The buttons of a window stand over the faces, and the title begins where the names do. */}
      <View
        class="min-h-11 flex-row items-center gap-3 pr-3 pb-1"
        style={{ paddingLeft: 20 + (windowed() ? PUSH : 0) }}
      >
        <If when={page() === "folder" && !choosing() && query() === null} else={<Title of={title()} />}>
          <MenuButton items={folderItems} class="min-w-0 shrink">
            {() => (
              <View role="button" accessibilityLabel={pageName()} class="flex-row items-center gap-1.5">
                <Title of={pageName()} />
                <Icon name="chevron-down" class="size-5" />
              </View>
            )}
          </MenuButton>
        </If>
        <View class="min-w-0 flex-1 flex-row items-center justify-end gap-1.5">
          <If when={only()}>
            {(one) => (
              <>
                <View class={`size-2 rounded-full bg-account-${one().color + 1}`} />
                <Text class="min-w-0 shrink truncate text-sm text-muted-foreground">{one().label}</Text>
              </>
            )}
          </If>
        </View>
        <If when={!choosing() && clears()}>
          <Word label={t("clear…")} onPress={() => void clear()} />
        </If>
        <If when={rows().some(({ type }) => type === "thread")}>
          {/* Picks letters by hand, and then all of them. */}
          <Word
            label={t(choosing() ? "act.pick.all" : "act.pick")}
            onPress={() => (choosing() ? pickAll() : choosing.set(true))}
          />
        </If>
      </View>
      <If when={query() !== null}>
        <View class="pl-5">
          <Filters />
        </View>
      </If>
      <View class="-mr-1 pl-2">
        <Status />
      </View>
    </View>
  );
}

/** A button that is only its word, for what is done to the whole page. */
const Word = (props: { label: string; onPress: () => void }) => (
  <View
    role="button"
    accessibilityLabel={props.label}
    onPress={props.onPress}
    hitSlop={{ top: 12, bottom: 12, left: 6, right: 6 }}
    class="shrink-0 active:opacity-50"
  >
    <Text class="text-base text-primary">{props.label}</Text>
  </View>
);

const Title = (props: { of: string }) => (
  <Text
    role="header"
    maxFontSizeMultiplier={1.4}
    class="min-w-0 shrink truncate text-3xl font-bold tracking-[-0.022em] text-foreground"
  >
    {props.of}
  </Text>
);
