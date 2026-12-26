import {
  type Bounds,
  colorScheme,
  createAnimatedValue,
  effect,
  Image,
  type JSX,
  platform,
  Scroll,
  signal,
  Text,
  View,
  type ViewRef,
} from "nsh";
import { type MenuItem, titleBar } from "nsh/desktop";
import { t } from "nsh/i18n";
import night from "../assets/lihua-night.svg";
import day from "../assets/lihua.svg";
import { pages } from "../src/commands";
import { desk, RAIL } from "../src/desk";
import { compose, onDesk } from "../src/letters";
import {
  account,
  accounts,
  agents,
  go,
  kept,
  landing,
  leaving,
  news,
  onlyAccount,
  page,
  type Page,
  query,
  tidied,
  waiting,
  type Where,
} from "../src/mail";
import { keyOf, type Shortcut } from "../src/shortcuts";
import { signIn } from "../src/signin";
import { aloud, many, offline, spaced } from "../src/text";
import { openSettings } from "../src/windows";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { hang } from "../ui/menu";
import { Tip } from "../ui/Tip";
import { BLANK } from "./Composer";
import { bring, follow, unfold } from "./motion";
import { paper } from "./Paper";

/** Where letters go once they are dealt with, for them to fly there. */
const places = new Map<Where, ViewRef>();
export const placeOf = (page: Where) => places.get(page);

/** Some room is left where another kind of place begins, as much as the lowest window has. */
const begins: Page[] = ["sent", "trash"];
const gap = (page: Page) => (!begins.includes(page) ? "mt-px" : desk().height < 640 ? "mt-1.5" : "mt-3");

/** At the left, always the same: something to write on, every place a letter can be in, and whose mail this is. */
export function Rail() {
  const spots = signal<Partial<Record<Page, Bounds>>>({});
  /** The buttons of the window lie over it on a Mac, in full screen too, so that nothing moves. */
  const top = () => (platform.os === "macos" || titleBar().left ? 48 : 12);
  return (
    <View
      class="absolute inset-y-0 left-0 z-20 items-center pb-2.5"
      style={{ width: RAIL, paddingTop: top() }}
      desktop={{ windowDrag: true }}
    >
      <Blank />
      <Scroll scrollbar={false} class="mt-2 min-h-0 w-full flex-1" contentClass="items-center">
        <View role="tablist" class="items-center">
          <Here at={spots()[page()]} seen={query() === null} />
          <Each of={pages}>
            {(one) => {
              const [name, icon, shortcut] = one();
              return (
                <Tab
                  page={name}
                  icon={icon}
                  shortcut={shortcut}
                  onLayout={(e) => spots.set({ ...spots(), [name]: e.bounds })}
                />
              );
            }}
          </Each>
        </View>
      </Scroll>
      <If when={agents().length}>
        <Spot
          icon="bot"
          label={t("agents.short")}
          shortcut="activity"
          on={page() === "activity" && query() === null}
          said={tidied().length ? t("tidied.short", { count: tidied().length }) : ""}
          onPress={() => go("activity")}
        >
          <If when={tidied().length}>
            <View class="absolute top-1.5 left-[41px] size-2 rounded-full bg-primary" />
          </If>
        </Spot>
      </If>
      <Spot icon="settings" label={t("settings")} shortcut="settings" onPress={() => openSettings()} />
      <Whose />
    </View>
  );
}

/** Lies under the place one is at, and glides to the next. What is found lies in none of them. */
function Here(props: { at?: Bounds; seen: boolean }) {
  let glass!: ViewRef;
  effect(() => {
    void props.at;
    follow(glass, { type: "spring", stiffness: 420, damping: 38 });
  });
  return (
    <View
      ref={glass}
      class={`absolute rounded-[13px] bg-glass-press shadow-xs ring-1 ring-border transition-opacity duration-160 ${props.seen && props.at ? "" : "opacity-0"}`}
      style={{
        left: props.at?.origin.x ?? 0,
        top: props.at?.origin.y ?? 0,
        width: props.at?.size.width ?? 0,
        height: props.at?.size.height ?? 0,
      }}
    />
  );
}

/** Gives way for a moment when something comes to it. */
function pulse(page: Page) {
  const push = createAnimatedValue(0);
  effect(() => {
    if (landing() !== page) return;
    push.set(1);
    bring(push, 0, { stiffness: 260, damping: 12 });
  });
  return { transform: [{ scale: push.interpolate({ inputRange: [0, 1], outputRange: [1, 1.16] }) }] };
}

const box = `h-[45px] w-[62px] items-center justify-center gap-[3px] rounded-[13px] transition-colors duration-120 ${focus}`;
const word = "text-[11px]/[13px]";

/** A place letters can be in. How many wait there for the user is told, and nothing else is counted. */
function Tab(props: { page: Page; icon: IconName; shortcut: Shortcut; onLayout: (e: { bounds: Bounds }) => void }) {
  const { page: name, icon, shortcut } = props;
  const on = () => page() === name && query() === null;
  const count = () => (name === "inbox" ? news() : name === "drafts" ? kept().length : 0);
  const label = () => t(`page.${name}`);
  return (
    <View
      ref={(view: ViewRef) => places.set(name, view)}
      role="tab"
      accessibilityLabel={aloud(
        label(),
        count() ? t(name === "inbox" ? "tab.unread" : "count.drafts", { count: count() }) : "",
      )}
      accessibilityState={{ selected: on() }}
      tooltip={<Tip label={label()} shortcut={keyOf(shortcut)} beside />}
      onLayout={props.onLayout}
      onPress={() => go(name)}
      class={`${gap(name)} ${on() ? "" : "hover:bg-glass-hover active:bg-glass"} ${box}`}
      style={pulse(name)}
    >
      <Icon name={icon} class={`size-[19px] ${on() ? "tint-primary" : ""}`} />
      <Text
        maxFontSizeMultiplier={1.12}
        class={`${word} ${on() ? "font-semibold text-foreground" : "font-medium text-muted-foreground"}`}
      >
        {label()}
      </Text>
      <If when={count()}>
        <If
          when={name === "drafts" && waiting().length}
          else={
            <Text
              maxFontSizeMultiplier={1.12}
              class={`absolute top-1 left-[42px] text-[11px]/[15px] font-semibold ${name === "inbox" ? "text-primary" : "text-muted-foreground"}`}
              style={{ fontVariant: ["tabular-nums"] }}
            >
              {many(count())}
            </Text>
          }
        >
          {/* What an assistant wrote waits on blue paper. */}
          <View class="absolute top-[3px] left-[39px] h-4 min-w-4 items-center justify-center rounded-[5px] bg-blue px-1 ring-1 ring-blue-line">
            <Text maxFontSizeMultiplier={1.12} class="text-[11px]/[15px] font-semibold text-blue-ink">
              {many(count())}
            </Text>
          </View>
        </If>
      </If>
    </View>
  );
}

/** What else stands on the rail. */
function Spot(props: {
  icon: IconName;
  label: string;
  /** What is to be known about it, for whoever has it read out. */
  said?: string;
  shortcut?: Shortcut;
  on?: boolean;
  onPress: () => void;
  children?: JSX.Element;
}) {
  return (
    <View
      role="button"
      accessibilityLabel={aloud(props.label, props.said)}
      accessibilityState={{ selected: props.on }}
      tooltip={props.shortcut ? <Tip label={props.label} shortcut={keyOf(props.shortcut)} beside /> : undefined}
      onPress={props.onPress}
      class={`mt-px ${props.on ? "bg-glass-press ring-1 ring-border" : "hover:bg-glass-hover active:bg-glass"} ${box}`}
    >
      <Icon name={props.icon} class={`size-[19px] ${props.on ? "tint-primary" : ""}`} />
      <Text
        maxFontSizeMultiplier={1.12}
        class={`${word} ${props.on ? "font-semibold text-foreground" : "font-medium text-muted-foreground"}`}
      >
        {props.label}
      </Text>
      {props.children}
    </View>
  );
}

/** The cat, with everything about the mailboxes behind it, and the one that is shown. */
function Whose() {
  let cat!: ViewRef;
  const shown = () => accounts().find(({ id }) => id === account());
  const name = () => shown()?.label ?? t(accounts().length > 1 ? "accounts.all.short" : "accounts");
  /** One that only the user can help. */
  const troubled = () => accounts().find(({ error }) => error && !offline(error));
  const help = () => troubled() && spaced(t("accounts.troubled", { name: troubled()!.label }));
  const line = { type: "separator" } as const;
  const items = (): MenuItem[] => [
    ...(help()
      ? [{ label: help()!, symbol: "exclamationmark.circle", onSelect: () => openSettings("accounts") }, line]
      : []),
    ...(accounts().length > 1
      ? [
          { label: t("accounts.all"), checked: !account(), onSelect: () => account() && onlyAccount(account()) },
          ...accounts().map(({ id, label, email }) => ({
            label: label === email ? email : `${label}　${email}`,
            checked: account() === id,
            onSelect: () => account() !== id && onlyAccount(id),
          })),
          line,
        ]
      : []),
    { label: t("account.add…"), symbol: "plus", onSelect: () => signIn() },
    line,
    { label: t("settings…"), symbol: "gearshape", shortcut: keyOf("settings"), onSelect: () => openSettings() },
  ];
  return (
    <View
      ref={cat}
      role="button"
      accessibilityLabel={aloud(t("accounts"), name(), help())}
      onPress={() => void hang(cat, items())}
      class={`mt-1 h-[52px] w-[66px] items-center justify-center gap-[3px] rounded-[13px] transition-colors duration-120 hover:bg-glass-hover active:bg-glass ${focus}`}
    >
      <Image src={colorScheme() === "dark" ? night : day} class="h-[25px] w-[26px]" />
      <View class="max-w-full flex-row items-center gap-0.5">
        <If when={shown()}>
          {(one) => <View class={`mr-0.5 size-1.5 shrink-0 rounded-full bg-account-${one().color + 1}`} />}
        </If>
        <Text maxFontSizeMultiplier={1.12} class={`min-w-0 shrink truncate font-medium text-muted-foreground ${word}`}>
          {name()}
        </Text>
      </View>
      <Icon name="chevron-down" class="absolute top-[17px] right-[7px] size-2.5" />
      <If when={troubled()}>
        <View class="absolute top-0.5 right-3.5 size-3 rounded-full border-2 border-desk bg-destructive" />
      </If>
    </View>
  );
}

/** What it shares with the page it opens into. One that was sent off does not come back here. */
const shared = (what: string) => (leaving().length ? undefined : what);

/** Blue paper to write on. It opens into a page and is gone from here for as long as that lies on the desk. */
const Blank = () => (
  <View class="h-[50px] w-[56px]">
    <If when={!onDesk()}>
      <View
        sharedElement={shared(BLANK)}
        sharedTransition={unfold}
        sharedResize="clip"
        role="button"
        accessibilityLabel={t("compose")}
        tooltip={<Tip label={t("compose")} shortcut={keyOf("compose")} beside />}
        onPress={() => compose()}
        class={`absolute inset-0 items-center justify-center rounded-[10px] shadow-sm ring-1 ring-blue-line ${focus} ${paper.blue}`}
      >
        <View sharedElement={shared(`${BLANK} word`)} sharedTransition={unfold} class="items-center gap-[3px]">
          <Icon name="square-pen" class="size-[18px] tint-blue-ink" />
          <Text maxFontSizeMultiplier={1.12} class={`font-semibold text-blue-ink ${word}`}>
            {t("compose")}
          </Text>
        </View>
      </View>
    </If>
  </View>
);
