import { Text, View } from "nsh";
import { t } from "nsh/i18n";
import { query, search, sieve, type Sieve, sieves, sift, unclear, wanted } from "../src/mail";
import { engine } from "../src/native";
import { nameOf } from "../src/text";
import { focus } from "../ui/focus";
import { Stamp } from "./Stamp";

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
