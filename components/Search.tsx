import { effect, type InputRef, keymap, signal, Text, View } from "nsh";
import { Input } from "nsh/base";
import { t } from "nsh/i18n";
import { desk, TOP } from "../src/desk";
import { move, openTop, query, search, sieve, type Sieve, sieves, sift, unclear, wanted } from "../src/mail";
import { engine } from "../src/native";
import { keyOf } from "../src/shortcuts";
import { nameOf } from "../src/text";
import { IconButton } from "../ui/Button";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import { Tip } from "../ui/Tip";
import { Stamp } from "./Stamp";

const TALL = 34;

/** Over the list, where what is found will lie. */
export function Search() {
  const on = () => query() !== null;
  const typing = signal(false);
  let input: InputRef | undefined;
  effect(() => void (on() && input?.focus()));
  // The arrows go through what was found while the user types.
  effect(() => {
    if (typing())
      return keymap.bind(
        { down: () => move(1), up: () => move(-1) },
        { when: "always", repeat: true, passThrough: true },
      );
  });
  return (
    <View
      role={on() ? undefined : "button"}
      accessible={!on()}
      focusable={!on()}
      accessibilityLabel={on() ? undefined : t("search")}
      tooltip={on() ? undefined : <Tip label={t("search")} shortcut={keyOf("search")} />}
      onPress={() => (on() ? input?.focus() : search(""))}
      class={`absolute z-20 flex-row items-center gap-2.5 rounded-full pr-1 pl-3.5 ring-1 transition-colors duration-120 ${focus} ${on() ? "bg-glass-press ring-ring/70" : "bg-glass ring-border hover:bg-glass-press"}`}
      style={{ left: desk().list.left, width: desk().list.width - 8, top: (TOP - TALL) / 2, height: TALL }}
    >
      <Icon name="search" class="size-[15px]" />
      <If when={on()} else={<Text class="text-sm text-muted-foreground">{t("search")}</Text>}>
        <Input
          ref={input}
          autoFocus
          value={query() ?? ""}
          onChange={(e) => search(e.value)}
          onSubmit={openTop}
          onFocus={() => typing.set(true)}
          onBlur={() => typing.set(false)}
          accessibilityLabel={t("search")}
          placeholder={t("search.placeholder")}
          class="h-full min-w-0 flex-1 text-sm text-foreground placeholder:text-muted-foreground"
        />
        <IconButton small icon="x" label={t("close")} shortcut="escape" onPress={() => search(null)} />
      </If>
    </View>
  );
}

const words = { "has:file": "search.files", "is:unread": "unread", "newer_than:7d": "search.recent" } as const;

/** Leaves only some of what is found. */
export const Sieves = () => (
  <View class="shrink-0 flex-row flex-wrap gap-1.5 pt-1 pr-2 pb-2.5">
    <Each of={sieves}>
      {(by) => {
        const on = () => sieve().includes(by());
        return (
          <View
            role="button"
            accessibilityLabel={t(words[by() as Sieve])}
            accessibilityState={{ selected: on() }}
            onPress={() => sift(by())}
            class={`h-7 justify-center rounded-full px-3 ring-1 transition-colors duration-120 ${focus} ${on() ? "bg-primary ring-primary" : "bg-glass ring-border hover:bg-glass-press"}`}
          >
            <Text class={`text-[13px]/[18px] font-medium ${on() ? "text-primary-foreground" : "text-foreground"}`}>
              {t(words[by() as Sieve])}
            </Text>
          </View>
        );
      }}
    </Each>
  </View>
);

/** Those the user writes with most, for a search to begin with one of them, or to go on so where nothing was found. */
export function Familiar() {
  const people = engine.contacts("").slice(0, 7);
  return (
    <View class="pr-2">
      <If when={wanted()}>
        <Text role="header" class="px-2.5 pt-3 text-base font-semibold text-foreground">
          {unclear() ? t("search.unclear", { text: query()!.trim() }) : t("empty.search")}
        </Text>
      </If>
      <If when={people.length}>
        <Text class="px-2.5 pt-2 pb-1.5 text-[13px]/[18px] text-muted-foreground">
          {t(wanted() ? "search.again" : "search.people")}
        </Text>
      </If>
      <Each of={people}>
        {(person) => (
          <View
            role="button"
            accessibilityLabel={nameOf(person())}
            onPress={() => search(nameOf(person()))}
            class={`min-h-11 flex-row items-center gap-3 rounded-[12px] px-2.5 transition-colors duration-120 hover:bg-glass-hover active:bg-glass ${focus}`}
          >
            <Stamp of={person().address} name={nameOf(person())} class="w-6" />
            <Text class="min-w-0 shrink truncate text-base text-foreground">{nameOf(person())}</Text>
          </View>
        )}
      </Each>
    </View>
  );
}
