import { computed, linkedSignal, signal, Text, View } from "nsh";
import { t } from "nsh/i18n";
import { attempt, loads, prioritize, set, settings } from "../../src/mail";
import { type Contact, engine } from "../../src/native";
import { isEverybody, nameOf, spaced } from "../../src/text";
import { Button } from "../../ui/Button";
import { Field, Group, Setting } from "../../ui/Form";
import { Switch } from "../../ui/Switch";

/** With more than these it is quicker to type a name than to look for it. */
const MANY = 10;
/** So many show at first, and so many more every time. */
const MORE = 20;

/** Who may write: whether the user is asked about somebody new, and whom they put first or block. */
export function Senders() {
  const priority = computed(() => (loads(), engine.senders("priority")));
  const blocked = computed(() => (loads(), engine.senders("blocked")));
  const words = signal("");
  return (
    <>
      <Group>
        <Setting label={t("settings.screener")} note={t("settings.screener.note")}>
          <Switch
            label={t("settings.screener")}
            checked={settings().screener}
            onChange={(screener) => set({ screener })}
          />
        </Setting>
      </Group>
      <If when={priority().length + blocked().length > MANY || words()}>
        <Field
          label={t("settings.senders.find")}
          placeholder={t("settings.senders.find")}
          value={words()}
          onChange={words.set}
        />
      </If>
      <Some of="priority" them={priority()} words={words()} />
      <Some of="blocked" them={blocked()} words={words()} />
    </>
  );
}

/** Whether somebody is meant. Where everybody at a company is blocked, each of them is found as well. */
function fits(one: Contact, words: string) {
  const wanted = words.trim().toLowerCase();
  if (isEverybody(one.address) && wanted.endsWith(one.address)) return true;
  return `${nameOf(one)}\n${one.address}`.toLowerCase().includes(wanted);
}

/** Those the user wants to hear from first, or not at all, for whoever thinks better of it. */
function Some(props: { of: "priority" | "blocked"; them: Contact[]; words: string }) {
  const them = computed(() => props.them.filter((one) => fits(one, props.words)));
  const shown = linkedSignal(() => (props.words, MORE));
  const rest = () => them().length - shown();
  const back = (one: Contact) => {
    if (props.of === "priority") return prioritize(one.address, false);
    attempt(() => engine.welcome(one.address), spaced(t("said.welcome", { name: nameOf(one) })));
  };
  return (
    <Group title={t(`settings.${props.of}`)} note={t(`settings.${props.of}.note`)}>
      <Each of={them().slice(0, shown())} key={({ address }) => address}>
        {(one) => (
          <Setting label={nameOf(one())} note={one().name ? one().address : undefined}>
            <Button small label={t(`settings.${props.of}.back`)} of={nameOf(one())} onPress={() => back(one())} />
          </Setting>
        )}
      </Each>
      <If when={!them().length}>
        <Text class="py-2 text-sm text-muted-foreground">
          {t(props.them.length ? "settings.senders.lost" : "settings.senders.none")}
        </Text>
      </If>
      <If when={rest() > 0}>
        <View class="flex-row border-t border-border pt-3">
          <Button
            kind="quiet"
            label={t("settings.senders.more", { count: Math.min(rest(), MORE) })}
            onPress={() => shown.update((n) => n + MORE)}
            class="-ml-4"
          />
        </View>
      </If>
    </Group>
  );
}
