import { computed, Text, View } from "nsh";
import { t } from "nsh/i18n";
import { around, type Match } from "../src/find";
import {
  filters,
  folder,
  found,
  goTo,
  inside,
  isAt,
  isOnly,
  narrow,
  page,
  query,
  rows,
  take,
  toggle,
} from "../src/mail";
import { type By, type Filter, lettersOf, type Offer, operators, usual } from "../src/search";
import { aloud, nameOf } from "../src/text";
import { focus, focusWithin } from "../ui/focus";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { Key } from "../ui/Key";
import { type Items, MenuButton } from "../ui/Menu";
import { rowText, touch } from "../ui/touch";
import { FACE, Marked } from "./rows";
import { Face } from "./Stamp";

/**
 * What a search is narrowed down by, and beside it what is asked for most, which stays where it is. Nothing of that goes
 * with the open letter alone.
 */
export function Filters() {
  const always = computed(() => (inside() ? [] : usual(page(), folder())));
  const others = () => filters().filter(({ text }) => !always().some((one) => one.text === text));
  return (
    <View class="shrink-0 flex-row flex-wrap gap-1.5 pt-1 pr-2 pb-2.5">
      <Each of={others()} key={({ text }) => text}>
        {(filter) => (
          <If when={filter().who} else={<Pill of={filter()} icon="x" onPress={() => toggle(filter())} />}>
            <MenuButton items={() => ways(filter())} class="max-w-full">
              {() => <Pill of={filter()} icon="chevron-down" />}
            </MenuButton>
          </If>
        )}
      </Each>
      <Each of={always()} key={({ text }) => text}>
        {(filter) => <Pill of={filter()} onPress={() => toggle(filter())} />}
      </Each>
    </View>
  );
}

/** One that is on is filled. */
function Pill(props: { of: Filter; icon?: IconName; onPress?: () => void }) {
  const on = () => isOnly(props.of);
  return (
    <View
      role="button"
      accessibilityLabel={props.of.label}
      accessibilityState={{ selected: on() }}
      onPress={props.onPress}
      class={`${touch ? "min-h-9" : "min-h-7"} max-w-full flex-row items-center gap-1 rounded-full px-3 ring-1 transition-colors duration-120 ${props.icon ? "pr-2" : ""} ${focus} ${on() ? "bg-primary ring-primary" : "bg-glass ring-border hover:bg-glass-press"}`}
    >
      <Text
        class={`min-w-0 shrink truncate text-small font-medium ${on() ? "text-primary-foreground" : "text-foreground"}`}
      >
        {props.of.label}
      </Text>
      <If when={props.icon}>{(icon) => <Icon name={icon()} class="size-3 tint-primary-foreground" />}</If>
    </View>
  );
}

/** What somebody may have to do with the letters, and not to ask for them any more. */
function ways(filter: Filter): Items {
  const { by, ...who } = filter.who!;
  const put = (to: By) => narrow(filters().map((one) => (one.text === filter.text ? lettersOf(who, to) : one)));
  return [
    (["from", "to", "with"] as const).map((to) => ({
      label: lettersOf(who, to).label,
      checked: to === by,
      onSelect: () => put(to),
    })),
    [{ label: t("search.without"), icon: "x", onSelect: () => toggle(filter) }],
  ];
}

/** Somebody, or something else, that may be meant by what was typed. The keys that are in the field may be at it. */
export function OfferRow(props: { offer: Offer }) {
  const offer = () => props.offer;
  return (
    <View
      role="button"
      accessibilityLabel={aloud(offer().label, offer().aside)}
      accessibilityState={{ selected: isAt(offer()) }}
      onPress={() => take(offer())}
      class={`${touch ? "min-h-12" : "min-h-10"} flex-row items-center gap-3 rounded-[12px] pr-3 pl-5 transition-colors duration-120 active:bg-glass ${focusWithin} ${isAt(offer()) ? "bg-glass-press" : "hover:bg-glass-hover"}`}
    >
      <View class="items-center" style={{ width: FACE }}>
        <If when={offer().icon}>{(icon) => <Icon name={icon()} class={touch ? "size-5" : "size-4"} />}</If>
        <If when={offer().company}>{(address) => <Face machine of={address()} name={offer().label} size={28} />}</If>
        <If when={offer().company ? undefined : offer().who}>
          {(who) => <Face of={who().address} name={nameOf(who())} size={28} />}
        </If>
      </View>
      <Text class={`min-w-0 shrink truncate ${rowText} text-foreground`}>{offer().label}</Text>
      <Text class="min-w-0 flex-1 truncate text-small text-aside">{offer().aside}</Text>
      <If when={touch ? undefined : offer().shortcut}>{(shortcut) => <Key shortcut={shortcut()} />}</If>
    </View>
  );
}

/** A place in the open letter, by the words around it. */
export function MatchRow(props: { match: Match }) {
  const words = computed(() => around(props.match));
  return (
    <View
      role="button"
      accessibilityLabel={words().join("")}
      accessibilityState={{ selected: isAt(props.match) }}
      onPress={() => goTo(props.match)}
      class={`rounded-[12px] py-2 pr-3 pl-5 transition-colors duration-120 active:bg-glass ${focusWithin} ${isAt(props.match) ? "bg-glass-press" : "hover:bg-glass-hover"}`}
    >
      <Text class="line-clamp-2 text-small text-muted-foreground">
        <Marked of={words()} />
      </Text>
    </View>
  );
}

/** What else can be typed. Each begins one of these, and the field goes on with what may follow. */
export const Operators = () => (
  <View class="pt-4 pr-2 pl-5">
    <Text class="pb-2 text-small font-semibold text-muted-foreground">{t("search.ways")}</Text>
    <View class="flex-row flex-wrap gap-1.5">
      <Each of={operators}>
        {(operator) => (
          <View
            role="button"
            accessibilityLabel={operator()}
            onPress={() => take({ words: operator(), filters: filters() })}
            class={`${touch ? "min-h-9 px-3" : "min-h-6 px-2"} justify-center rounded-[7px] bg-glass ring-1 ring-border transition-colors duration-120 hover:bg-glass-press ${focus}`}
          >
            <Text class="font-mono text-xs text-muted-foreground">{operator()}</Text>
          </View>
        )}
      </Each>
    </View>
  </View>
);

/** That there is nothing, and what may help. */
export const Nothing = () => (
  <If when={(inside() ? query()?.trim() : found()) && !rows().length}>
    <View class="pt-3 pr-2 pl-5">
      <Text role="header" class="text-base font-semibold text-foreground">
        {found()?.unclear ? t("search.unclear", { text: query()?.trim() ?? "" }) : t("empty.search")}
      </Text>
      <Text class="pt-1 text-small text-muted-foreground">{t(filters().length ? "search.wider" : "search.again")}</Text>
    </View>
  </If>
);
