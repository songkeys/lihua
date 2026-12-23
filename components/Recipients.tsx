import { cleanup, effect, keymap, type Signal, signal, Text, View } from "nsh";
import { Combobox } from "nsh/base";
import { t } from "nsh/i18n";
import { engine, type Person } from "../src/native";
import { nameOf } from "../src/text";
import { popup } from "../ui/Select";

const ADDRESS = /^[^\s@<>,;]+@[^\s@<>,;]+\.[^\s@<>,;]+$/;

/** An address as people write them: `tom@x.com`, `Tom Whitfield <tom@x.com>`. */
function typed(text: string): Person | null {
  const [, name = "", address = text.trim()] = text.match(/^\s*"?(.*?)"?\s*<(.+)>\s*$/) ?? [];
  return ADDRESS.test(address) ? { name, address: address.toLowerCase() } : null;
}

/** People a letter goes to: known ones by a few letters of their name, others by address. */
export function Recipients(props: {
  label: string;
  people: Signal<Person[]>;
  autoFocus?: boolean;
  children?: unknown;
}) {
  const { people } = props;
  const text = signal("");
  const focused = signal(false);
  const found = (): Person[] => {
    const wanted = text().trim();
    if (!wanted) return [];
    const known = engine.contacts(wanted).map(({ name, address }) => ({ name, address }));
    const other = typed(wanted);
    const all = other && !known.some((p) => p.address === other.address) ? [...known, other] : known;
    return all.filter((p) => !people().some((there) => there.address === p.address));
  };
  const add = (person: Person | null) => {
    if (person && !people().some((there) => there.address === person.address)) people.set([...people(), person]);
    text.set("");
  };
  // With nothing typed, Backspace takes the last one back.
  effect(() => {
    if (focused() && !text() && people().length) {
      cleanup(keymap.bind("backspace", () => people.set(people().slice(0, -1)), { when: "always", forFocus: true }));
    }
  });
  return (
    <View
      class="min-h-10 flex-row items-center gap-2"
      onFocusIn={() => focused.set(true)}
      onFocusOut={() => {
        focused.set(false);
        add(typed(text()));
      }}
    >
      <Text class="w-12 shrink-0 self-start text-sm/[40px] text-faint">{props.label}</Text>
      <Combobox
        class="min-h-10 flex-1 flex-row flex-wrap items-center gap-1.5 py-1.5"
        accessibilityLabel={props.label}
        autoFocus={props.autoFocus}
        filterable={false}
        multiple
        value={people().map((p) => p.address)}
        items={found().map((p) => ({ value: p.address, title: nameOf(p) }))}
        query={text()}
        open={focused() && found().length > 0}
        onQueryChange={(e) => {
          // A comma ends an address, and so does pasting several.
          const parts = e.query.split(/[,;，；]\s*/);
          if (parts.length > 1) {
            for (const part of parts.slice(0, -1)) add(typed(part));
          }
          text.set(parts.at(-1)!);
        }}
        onChange={(e) => add(found().find((p) => e.value.includes(p.address)) ?? null)}
        inputClass="h-7 min-w-32 flex-1 text-sm text-foreground"
        offset={4}
        popupClass={`${popup} min-w-72`}
        popupMacos={{ backdrop: { material: "menu", blending: "behindWindow" } }}
        itemClass="h-8 flex-row items-center rounded-[7px] px-2.5 focus:bg-selected"
        renderItem={(entry) => (
          <View class="flex-1 flex-row items-center gap-2">
            <Text class="shrink truncate text-sm text-popover-foreground">{entry.title}</Text>
            <Text class="flex-1 truncate text-sm text-faint">{entry.title === entry.value ? "" : entry.value}</Text>
          </View>
        )}
        prefix={
          <Each of={people()} key={(p) => p.address}>
            {(person) => (
              <View
                class="h-7 flex-row items-center rounded-[8px] bg-press px-2.5"
                accessibilityLabel={`${nameOf(person())}, ${person().address}`}
                accessibilityHint={t("recipient.remove")}
                role="button"
                onPress={() => people.set(people().filter((p) => p.address !== person().address))}
              >
                <Text class="text-sm text-foreground">{nameOf(person())}</Text>
              </View>
            )}
          </Each>
        }
      />
    </View>
  );
}
