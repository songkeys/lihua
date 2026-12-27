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
import { titleBar } from "nsh/desktop";
import { t } from "nsh/i18n";
import night from "../assets/lihua-night.svg";
import day from "../assets/lihua.svg";
import { pages } from "../src/commands";
import { desk, RAIL, TOP } from "../src/desk";
import { FOLDERS } from "../src/folders";
import { stand } from "../src/later";
import {
  account,
  accounts,
  agents,
  folder,
  go,
  kept,
  landing,
  news,
  onlyAccount,
  page,
  type Page,
  query,
  tidied,
  waiting,
  type Where,
} from "../src/mail";
import { folderPages } from "../src/menus";
import { keyOf, type Shortcut } from "../src/shortcuts";
import { signIn } from "../src/signin";
import { aloud, many, offline, spaced } from "../src/text";
import { openSettings } from "../src/windows";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { type Items, MenuButton } from "../ui/Menu";
import { Tip } from "../ui/Tip";
import { bring, follow } from "./motion";

/** Where letters go once they are dealt with, for them to fly there. */
const places = new Map<Where, ViewRef>();
export const placeOf = (page: Where) => places.get(page);

/** Some room is left where another kind of place begins, as much as the lowest window has. */
const begins: Page[] = ["pinned", "trash"];
const gap = (page: Page) => (!begins.includes(page) ? "mt-px" : desk().height < 640 ? "mt-1.5" : "mt-3");

/** At the left, always the same: every place a letter can be in, by its sign alone, and whose mail this is. */
export function Rail() {
  const spots = signal<Partial<Record<Page, Bounds>>>({});
  /** The buttons of the window lie over it on a Mac, in full screen too, so that nothing moves. */
  const top = () => (platform.os === "macos" || titleBar().left ? TOP : 10);
  return (
    <View
      class="absolute inset-y-0 left-0 z-20 items-center pb-2.5"
      style={{ width: RAIL, paddingTop: top() }}
      desktop={{ windowDrag: true }}
    >
      <Scroll scrollbar={false} class="min-h-0 w-full flex-1" contentClass="items-center">
        <View role="tablist" class="items-center">
          <Here at={spots()[page()]} seen={query() === null} />
          <Each of={pages}>
            {(one) => {
              const [name, icon, shortcut] = one();
              return (
                <View class={gap(name)} onLayout={(e) => spots.set({ ...spots(), [name]: e.bounds })}>
                  {/* The user's folders are too many for the rail, and are chosen from a menu. */}
                  <If when={name === "folder"} else={<Tab page={name} icon={icon} shortcut={shortcut} />}>
                    <MenuButton beside="start" items={folderPages}>
                      {(open) => <Tab page={name} icon={icon} open={open()} />}
                    </MenuButton>
                  </If>
                </View>
              );
            }}
          </Each>
        </View>
      </Scroll>
      <If when={agents().length}>
        <Spot
          icon="bot"
          label={t("agents")}
          shortcut="activity"
          on={page() === "activity" && query() === null}
          said={tidied().length ? t("tidied.short", { count: tidied().length }) : ""}
          onPress={() => go("activity")}
        >
          <If when={tidied().length}>
            <View class="absolute top-[7px] left-[31px] size-2 rounded-full bg-primary" />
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
      class={`absolute rounded-[12px] bg-glass-press shadow-xs ring-1 ring-border transition-opacity duration-160 ${props.seen && props.at ? "" : "opacity-0"}`}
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

const box = `h-10 w-12 items-center justify-center rounded-[12px] transition-colors duration-120 ${focus}`;
/** What is not where one is. */
const other = "hover:bg-glass-hover active:bg-glass";

/**
 * A place letters can be in. How many wait there for the user is told, and nothing else is counted: drafts that were only
 * begun, as long as none of an assistant's waits.
 */
function Tab(props: { page: Page; icon: IconName; shortcut?: Shortcut; open?: boolean }) {
  const { page: name, icon, shortcut } = props;
  let place!: ViewRef;
  if (name === "folder") effect(() => stand(FOLDERS, place));
  const on = () => page() === name && query() === null;
  const count = () => (name === "inbox" ? news() : name === "drafts" ? waiting().length || kept().length : 0);
  const said = () => {
    if (name === "folder") return on() && folder();
    return count() > 0 && t(name === "inbox" ? "tab.unread" : "count.drafts", { count: count() });
  };
  return (
    <View
      ref={(view: ViewRef) => places.set(name, (place = view))}
      role="tab"
      accessibilityLabel={aloud(t(`page.${name}`), said())}
      accessibilityState={{ selected: on() }}
      tooltip={<Tip label={t(`page.${name}`)} shortcut={shortcut && keyOf(shortcut)} beside />}
      onPress={name === "folder" ? undefined : () => go(name)}
      class={`${on() ? "" : props.open ? "bg-glass" : other} ${box}`}
      style={pulse(name)}
    >
      <Icon name={icon} class={`size-5 ${on() ? "tint-primary" : ""}`} />
      <If when={count()}>
        <If
          when={name === "drafts" && waiting().length}
          else={
            <Text
              maxFontSizeMultiplier={1.12}
              class={`absolute top-[3px] left-[33px] text-[11px]/[14px] font-semibold ${name === "inbox" ? "text-primary" : "text-muted-foreground"}`}
              style={{ fontVariant: ["tabular-nums"] }}
            >
              {many(count())}
            </Text>
          }
        >
          {/* What an assistant wrote waits on blue paper. */}
          <View class="absolute top-0.5 left-[30px] h-4 min-w-4 items-center justify-center rounded-[5px] bg-blue px-1 ring-1 ring-blue-line">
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
  shortcut: Shortcut;
  on?: boolean;
  onPress: () => void;
  children?: JSX.Element;
}) {
  return (
    <View
      role="button"
      accessibilityLabel={aloud(props.label, props.said)}
      accessibilityState={{ selected: props.on }}
      tooltip={<Tip label={props.label} shortcut={keyOf(props.shortcut)} beside />}
      onPress={props.onPress}
      class={`mt-px ${props.on ? "bg-glass-press ring-1 ring-border" : other} ${box}`}
    >
      <Icon name={props.icon} class={`size-5 ${props.on ? "tint-primary" : ""}`} />
      {props.children}
    </View>
  );
}

/** The cat, with everything about the mailboxes behind it, and the color of the one that is shown alone. */
function Whose() {
  const shown = () => accounts().find(({ id }) => id === account());
  /** One that only the user can help. */
  const troubled = () => accounts().find(({ error }) => error && !offline(error));
  const help = () => troubled() && spaced(t("accounts.troubled", { name: troubled()!.label }));
  const items = (): Items => [
    help() ? [{ label: help()!, icon: "circle-alert", onSelect: () => openSettings("accounts") }] : [],
    accounts().length > 1
      ? [
          {
            label: t("accounts.all"),
            icon: "mail",
            checked: !account(),
            onSelect: () => account() && onlyAccount(account()),
          },
          ...accounts().map(({ id, label, email, color }) => ({
            label,
            dot: `bg-account-${color + 1}`,
            aside: label === email ? undefined : email,
            checked: account() === id,
            onSelect: () => account() !== id && onlyAccount(id),
          })),
        ]
      : [],
    [{ label: t("account.add…"), icon: "plus", onSelect: () => signIn() }],
  ];
  return (
    <MenuButton beside="end" items={items} class="mt-px">
      {(open) => (
        <View
          role="button"
          accessibilityLabel={aloud(t("accounts"), shown()?.label, help())}
          tooltip={<Tip label={shown()?.label ?? t("accounts")} beside />}
          class={`${open() ? "bg-glass" : other} ${box}`}
        >
          <Image src={colorScheme() === "dark" ? night : day} class="size-[30px]" />
          <If when={shown()}>
            {(one) => (
              <View
                class={`absolute right-[7px] bottom-[5px] size-2.5 rounded-full border-2 border-desk bg-account-${one().color + 1}`}
              />
            )}
          </If>
          <If when={troubled()}>
            <View class="absolute top-[3px] right-[7px] size-3 rounded-full border-2 border-desk bg-destructive" />
          </If>
        </View>
      )}
    </MenuButton>
  );
}
