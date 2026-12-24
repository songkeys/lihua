import { batch, cleanup, computed, effect, type InputRef, keymap, signal, Text, View } from "nsh";
import { Input, Popover } from "nsh/base";
import { t } from "nsh/i18n";
import { enter, type Field, type Letter, person } from "../src/letters";
import { engine, type Person } from "../src/native";
import { nameOf } from "../src/text";
import { popup } from "../ui/Select";

/** People a letter goes to: known ones by a few letters of their name, others by address. */
export function Recipients(props: { letter: Letter; field: Field; label: string; autoFocus?: boolean }) {
  const { letter, field } = props;
  const people = letter[field];
  const text = letter.typed[field];
  const focused = signal(false);
  let input!: InputRef;

  const found = computed((): Person[] => {
    const wanted = text().trim();
    if (!wanted) return [];
    const known = engine.contacts(wanted).map(({ name, address }) => ({ name, address }));
    const other = person(wanted);
    const all = other && !known.some((p) => p.address === other.address) ? [...known, other] : known;
    return all.filter((p) => !people().some((there) => there.address === p.address));
  });
  /** The list shows while typing, and which of it Return, Tab and a comma take. */
  const listed = signal(false);
  const at = signal(0);
  const open = () => listed() && found().length > 0;

  const add = (who: Person) =>
    batch(() => {
      enter(letter, field, who);
      text.set("");
    });
  const take = () => add(found()[at()]);
  const step = (by: number) => () => at.set((at() + by + found().length) % found().length);
  effect(() => {
    if (!open()) return;
    cleanup(keymap.bind({ up: step(-1), down: step(1) }, { when: "always", repeat: true }));
    cleanup(keymap.bind("enter", take, { when: "always" }));
    // Goes on to the next field as well.
    cleanup(keymap.bind("tab", take, { when: "always", passThrough: true }));
  });
  // With nothing typed, Backspace takes the last one back.
  effect(() => {
    if (focused() && !text() && people().length) {
      cleanup(keymap.bind("backspace", () => people.set(people().slice(0, -1)), { when: "always", forFocus: true }));
    }
  });

  const type = (value: string) =>
    batch(() => {
      at.set(0);
      listed.set(true);
      // A comma ends one, and so does a space or a new line after an address, as in a list that is pasted.
      const parts = value.replace(/(@[^\s,;<>]+>?)\s+/g, "$1,").split(/[,;，；]\s*/);
      const last = parts.pop()!;
      const nobody = parts.filter((part) => {
        const who = person(part) ?? (part.trim() && part === text() ? found()[0] : null);
        if (who) enter(letter, field, who);
        return !who && part.trim();
      });
      text.set([...nobody, last].filter(Boolean).join(", "));
    });

  return (
    <View
      class="min-h-10 flex-row items-center gap-2"
      onFocusIn={() => focused.set(true)}
      onFocusOut={() => {
        focused.set(false);
        const who = person(text());
        if (who) add(who);
      }}
    >
      <Text class="w-12 shrink-0 self-start text-sm/[40px] text-faint">{props.label}</Text>
      <Popover
        class="flex-1"
        open={open()}
        onOpenChange={(e) => !e.open && listed.set(false)}
        align="start"
        offset={4}
        popupClass={`${popup} min-w-72`}
        popupMacos={{ backdrop: { material: "menu", blending: "behindWindow" } }}
        trigger={
          <View class="min-h-10 flex-1 flex-row flex-wrap items-center gap-1.5 py-1.5" focusable={false}>
            <Each of={people()} key={(p) => p.address}>
              {(who) => (
                <View
                  class="h-7 flex-row items-center rounded-[8px] bg-press px-2.5"
                  accessibilityLabel={`${nameOf(who())}, ${who().address}`}
                  accessibilityHint={t("recipient.remove")}
                  role="button"
                  focusable={false}
                  onPress={() => people.set(people().filter((p) => p.address !== who().address))}
                >
                  <Text class="text-sm text-foreground">{nameOf(who())}</Text>
                </View>
              )}
            </Each>
            <Input
              ref={input}
              autoFocus={props.autoFocus}
              value={text()}
              onChange={(e) => type(e.value)}
              accessibilityLabel={props.label}
              autoCorrect={false}
              class={`h-7 min-w-32 flex-1 text-sm ${focused() ? "text-foreground" : "text-destructive"}`}
            />
          </View>
        }
      >
        <View role="listbox" accessibilityLabel={props.label}>
          <Each of={found()} key={(p) => p.address}>
            {(who, index) => (
              <View
                role="option"
                focusable={false}
                accessibilityState={{ selected: index() === at() }}
                class={`h-8 flex-row items-center gap-2 rounded-[7px] px-2.5 ${index() === at() ? "bg-selected" : "hover:bg-hover"}`}
                onPress={() => {
                  add(who());
                  input.focus();
                }}
              >
                <Text class="shrink truncate text-sm text-popover-foreground">{nameOf(who())}</Text>
                <Text class="flex-1 truncate text-sm text-faint">
                  {nameOf(who()) === who().address ? "" : who().address}
                </Text>
              </View>
            )}
          </Each>
        </View>
      </Popover>
    </View>
  );
}
