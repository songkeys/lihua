import { announce, batch, cleanup, computed, effect, fontScale, type InputRef, keymap, signal, Text, View } from "nsh";
import { Input, Popover } from "nsh/base";
import { t } from "nsh/i18n";
import { EDGE } from "../src/desk";
import { enter, type Field, type Letter, person } from "../src/letters";
import { engine, type Person } from "../src/native";
import { aloud, asTyped, nameOf } from "../src/text";
import { sizeHere } from "../src/windows";
import { backspace } from "../ui/backspace";
import { focus } from "../ui/focus";
import { popup } from "../ui/Select";
import { Tip } from "../ui/Tip";
import { touch } from "../ui/touch";
import { typing } from "../ui/typing";
import { Face } from "./Stamp";

const full = ({ name, address }: Person) => aloud(name, address);

/** People a letter goes to: known ones by a few letters of their name, others by address. */
export function Recipients(props: {
  ref: (input: InputRef) => void;
  letter: Letter;
  field: Field;
  label: string;
  autoFocus?: boolean;
  /** Where Tab goes from here, if not to what comes next. */
  onTab?: () => void;
  /** Return with nothing typed: everybody is on it. */
  onDone: () => void;
}) {
  const { letter, field } = props;
  const room = sizeHere();
  const people = letter[field];
  const text = letter.typed[field];
  const focused = signal(false);
  let input!: InputRef;
  // What was asked for is written here.
  effect(() => {
    const lacks = letter.lacks();
    if (lacks === "people" ? field === "to" : lacks === "address" && text() && !person(text())) input?.focus();
  });

  const found = computed((): Person[] => {
    const wanted = asTyped(text()).trim();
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
  // The keyboard stays in the field while one goes through them.
  effect(() => {
    const lit = open() ? found()[at()] : undefined;
    if (lit) announce(full(lit));
  });

  const add = (who: Person) => {
    batch(() => {
      enter(letter, field, who);
      text.set("");
      announce(t("recipient.added", { name: nameOf(who) }));
    });
    // An input method may still be at what they were found by.
    input.commitComposition();
  };
  /** Whoever typed a whole address sees which one is taken for it, and not only whose that is. */
  const take = () => {
    const lit = found()[at()];
    const typed = person(text());
    add(typed && typed.address !== lit.address ? { ...lit, name: "" } : lit);
  };
  /** A name written out in full is somebody too, if only one goes by it. */
  const whole = () => {
    const named = found().filter((p) => p.name === text().trim());
    return person(text()) ?? (named.length === 1 ? named[0] : null);
  };
  /** Return, also that of a phone's keyboard. From a name that nobody goes by it leads nowhere. */
  const done = () => {
    if (open()) return take();
    const who = whole();
    if (who) add(who);
    else if (!text().trim()) props.onDone();
  };
  const step = (by: number) => () => at.set((at() + by + found().length) % found().length);
  effect(() => {
    if (open()) cleanup(keymap.bind({ up: step(-1), down: step(1) }, { when: "always", repeat: true }));
  });
  effect(() => {
    if (!focused()) return;
    const tab = () => {
      if (open()) take();
      props.onTab?.();
    };
    if (open() || props.onTab) cleanup(keymap.bind("tab", tab, { when: "always", passThrough: !props.onTab }));
  });
  const onKeyPress = backspace(focused, text, () => people().length && people.set(people().slice(0, -1)));

  const type = (value: string) =>
    batch(() => {
      const lit = found()[at()];
      at.set(0);
      listed.set(true);
      // A comma ends one, and so does a space or a new line after an address, as in a list that is pasted.
      const parts = value.replace(/(@[^\s,;<>]+>?)\s+/g, "$1,").split(/[,;，；]\s*/);
      const last = parts.pop()!;
      const nobody = parts.filter((part) => {
        const who = person(part) ?? (part.trim() && part === text() ? lit : null);
        if (who) enter(letter, field, who);
        return !who && part.trim();
      });
      text.set([...nobody, last].filter(Boolean).join(", "));
    });

  return (
    <View
      class="min-w-0 flex-1"
      onFocusIn={() => focused.set(true)}
      onFocusOut={() => {
        focused.set(false);
        listed.set(false);
        const who = whole();
        if (who) add(who);
      }}
    >
      <Popover
        class="flex-1"
        open={open()}
        onOpenChange={(e) => !e.open && listed.set(false)}
        // Under a finger a press beside it would only close it, and it takes a second one to get to the next field.
        closeOnPressOutside={!touch}
        align="start"
        offset={4}
        margin={EDGE}
        popupClass={`${popup} min-w-76`}
        popupStyle={{ maxWidth: Math.min(room().width - 2 * EDGE, 440) }}
        popupMacos={{ backdrop: { material: "menu", blending: "behindWindow" } }}
        trigger={
          <View class="min-h-11 flex-1 flex-row flex-wrap items-center gap-1.5 py-2" focusable={false}>
            <Each of={people()} key={(p) => p.address}>
              {(who) => (
                <View
                  class={`min-h-7 max-w-full flex-row items-center gap-1.5 rounded-[7px] bg-blue-line pr-2.5 pl-1.5 active:opacity-70 ${focus}`}
                  accessibilityLabel={full(who())}
                  accessibilityHint={t("recipient.remove")}
                  tooltip={who().name ? <Tip label={who().address} /> : undefined}
                  role="button"
                  focusable={false}
                  onPress={() => people.set(people().filter((p) => p.address !== who().address))}
                >
                  <Face of={who().address} name={nameOf(who())} size={18} />
                  <Text class="shrink truncate text-sm text-blue-ink">{nameOf(who())}</Text>
                </View>
              )}
            </Each>
            <Input
              ref={(made: InputRef) => props.ref((input = made))}
              {...typing}
              autoFocus={props.autoFocus}
              value={text()}
              onChange={(e) => type(e.value)}
              onKeyPress={onKeyPress}
              submitBehavior="submit"
              onSubmit={done}
              returnKeyType="next"
              accessibilityLabel={props.label}
              placeholder={field === "to" && !people().length && fontScale() < 1.4 ? t("recipient.hint") : undefined}
              autoCorrect={false}
              autoCapitalize="none"
              keyboardType="email-address"
              class={`min-h-7 flex-1 text-base caret-primary placeholder:text-blue-ink/75 ${people().length && !text() ? "min-w-1" : "min-w-32"} ${focused() || !text() ? "text-blue-ink" : "text-destructive"}`}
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
                class={`min-h-10 flex-row items-center gap-2.5 rounded-[7px] pr-3 pl-2 ${index() === at() ? "bg-selected" : "hover:bg-hover"}`}
                onPress={() => {
                  add(who());
                  input.focus();
                }}
              >
                <Face of={who().address} name={nameOf(who())} size={24} />
                <Text class="shrink truncate text-sm text-popover-foreground">{nameOf(who())}</Text>
                <Text class="flex-1 truncate text-sm text-muted-foreground">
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
