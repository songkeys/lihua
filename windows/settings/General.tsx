import { colorScheme, computed, effect, type JSX, lifecycle, signal, Text, View } from "nsh";
import { Radio, RadioGroup } from "nsh/base";
import { t } from "nsh/i18n";
import { AppSettings } from "nsh/mobile";
import { silenced } from "../../src/alerts";
import { allTints, palette, type Tint } from "../../src/colors";
import { becomeMailApp, mailApp, readMailApp } from "../../src/links";
import { attempt, following, loads, mailbox, prioritize, set, settings } from "../../src/mail";
import { type Contact, engine } from "../../src/native";
import {
  type Appearance,
  appearance,
  atLogin,
  inTray,
  type Language,
  language,
  readAtLogin,
  setAppearance,
  setAtLogin,
  setInTray,
  setLanguage,
  setTextSize,
  setTint,
  setUpdatesItself,
  type TextSize,
  textSize,
  textSizes,
  tint,
  updatesItself,
} from "../../src/prefs";
import { nameOf, spaced } from "../../src/text";
import { hasTray } from "../../src/tray";
import { renews } from "../../src/updates";
import { Button } from "../../ui/Button";
import { focus } from "../../ui/focus";
import { Group, Setting } from "../../ui/Form";
import { Select } from "../../ui/Select";
import { Switch } from "../../ui/Switch";
import { touch } from "../../ui/touch";

export function General() {
  // The user may have chosen otherwise in the system's settings meanwhile.
  effect(() => {
    lifecycle();
    void readAtLogin();
    void readMailApp();
  });
  return (
    <>
      <Group>
        <Setting label={t("settings.appearance")}>
          <Looks<Appearance>
            label={t("settings.appearance")}
            value={appearance()}
            onChange={setAppearance}
            of={[
              { value: "system", name: t("settings.system"), picture: () => <DayAndNight /> },
              { value: "light", name: t("settings.light"), picture: () => <Desk by={palette(tint()).light} /> },
              { value: "dark", name: t("settings.dark"), picture: () => <Desk by={palette(tint()).dark} /> },
            ]}
          />
        </Setting>
        <Setting label={t("settings.tint")}>
          <Looks<Tint>
            label={t("settings.tint")}
            value={tint()}
            onChange={setTint}
            of={allTints.map((tint) => ({
              value: tint,
              name: t(`settings.tint.${tint}`),
              picture: () => <Swatch by={palette(tint)[colorScheme() === "dark" ? "dark" : "light"]} />,
            }))}
          />
        </Setting>
        <Setting label={t("settings.text")}>
          <Looks<TextSize>
            label={t("settings.text")}
            value={textSize()}
            onChange={setTextSize}
            of={(Object.keys(textSizes) as TextSize[]).map((size) => ({
              value: size,
              name: t(touch && size === "usual" ? "settings.system" : `settings.text.${size}`),
              picture: () => <Letter times={textSizes[size]} />,
            }))}
          />
        </Setting>
        <Setting label={t("settings.language")}>
          <Select<Language>
            label={t("settings.language")}
            value={language()}
            onChange={setLanguage}
            options={[
              { value: "system", title: t("settings.system") },
              { value: "en", title: "English" },
              { value: "zh", title: "简体中文" },
            ]}
          />
        </Setting>
        <If when={touch && silenced()}>
          <Setting label={t("settings.silenced")} note={t("settings.silenced.note")}>
            <Button small label={t("settings.silenced.open")} onPress={() => void AppSettings.open()} />
          </Setting>
        </If>
        <If when={!touch}>
          <Setting label={t("settings.mailApp")} note={t("settings.mailApp.note")}>
            <If
              when={mailApp()}
              else={<Button small label={t("settings.mailApp.become")} onPress={() => void becomeMailApp()} />}
            >
              <Text class="text-sm text-muted-foreground">{t("settings.mailApp.is")}</Text>
            </If>
          </Setting>
          <Setting
            label={t("settings.login")}
            note={t(following() ? "settings.login.note.server" : "settings.login.note")}
          >
            <Switch label={t("settings.login")} checked={atLogin()} onChange={setAtLogin} />
          </Setting>
        </If>
        <If when={hasTray}>
          <Setting label={t("settings.tray")} note={t("settings.tray.note")}>
            <Switch label={t("settings.tray")} checked={inTray()} onChange={setInTray} />
          </Setting>
        </If>
        <If when={renews}>
          <Setting label={t("settings.updates")} note={t("settings.updates.note")}>
            <Switch label={t("settings.updates")} checked={updatesItself()} onChange={setUpdatesItself} />
          </Setting>
        </If>
      </Group>
      <If when={mailbox()}>
        <Letters />
        <Senders of="priority" />
        <Senders of="blocked" />
      </If>
    </>
  );
}

/**
 * One of a few looks. Each is a small picture of itself, with its name under it. The one that is chosen has no heavier
 * letters, or the row would get wider with a long name.
 */
function Looks<T extends string>(props: {
  label: string;
  value: T;
  onChange: (value: T) => void;
  of: { value: T; name: string; picture: () => JSX.Element }[];
}) {
  return (
    <RadioGroup axis="horizontal" accessibilityLabel={props.label} class="-m-1 grid auto-cols-fr grid-flow-col gap-1">
      <Each of={props.of} key={(look) => look.value}>
        {(look) => (
          <Radio
            accessibilityLabel={look().name}
            checked={props.value === look().value}
            onChange={() => props.onChange(look().value)}
            class={`group items-center gap-1.5 rounded-[12px] p-1 ${focus}`}
          >
            <View class="self-stretch overflow-hidden rounded-[8px] ring-1 ring-input group-checked:ring-2 group-checked:ring-primary">
              {look().picture()}
            </View>
            <Text class="text-sm text-muted-foreground group-checked:text-foreground">{look().name}</Text>
          </Radio>
        )}
      </Each>
    </RadioGroup>
  );
}

type Colors = ReturnType<typeof palette>["light"];
const painted = (color: string) => ({ backgroundColor: color });

/** The desk in small: some letters at the left, and one that is open. */
function Desk(props: { by: Colors }) {
  const Line = (line: { class: string }) => (
    <View class={`h-[3px] rounded-full opacity-35 ${line.class}`} style={painted(props.by.foreground)} />
  );
  return (
    <View class="h-16 w-[100px]" style={painted(props.by.desk)}>
      <View class="absolute top-2.5 left-2 gap-1.5">
        <Line class="w-5" />
        <Line class="w-[22px]" />
        <Line class="w-4" />
      </View>
      <View class="absolute top-3 -bottom-1 left-14 w-9 rounded-[3px]" style={painted(props.by.blue)} />
      <View
        class="absolute top-2 -bottom-1 left-10 w-11 gap-1.5 rounded-[3px] px-1.5 pt-2.5"
        style={painted(props.by.paper)}
      >
        <Line class="w-5" />
        <Line class="w-full" />
        <Line class="w-7" />
      </View>
    </View>
  );
}

const DayAndNight = () => (
  <View class="flex-row">
    <View class="w-[50px] overflow-hidden">
      <Desk by={palette(tint()).light} />
    </View>
    <View class="w-[50px] overflow-hidden">
      <View class="-ml-[50px]">
        <Desk by={palette(tint()).dark} />
      </View>
    </View>
  </View>
);

/** The papers of one tint on its desk, with what is pressed on them. */
const Swatch = (props: { by: Colors }) => (
  <View class="h-10 w-11" style={painted(props.by.desk)}>
    <View class="absolute top-2 left-4 h-10 w-[22px] rounded-[3px]" style={painted(props.by["blue-low"])} />
    <View class="absolute top-2.5 left-1.5 h-10 w-6 rounded-[3px]" style={painted(props.by.paper)} />
    <View class="absolute bottom-2 left-2.5 h-[5px] w-4 rounded-full" style={painted(props.by.primary)} />
  </View>
);

/** The sizes differ by more here than they do, so that one sees it. */
const Letter = (props: { times: number }) => (
  <View class="h-11 min-w-16 items-center justify-center">
    <Text allowFontScaling={false} class="font-medium text-foreground" style={{ fontSize: 19 * props.times ** 2 }}>
      A
    </Text>
  </View>
);

/** What becomes of letters. Most of it the engine keeps with the mail. */
function Letters() {
  return (
    <Group title={t("settings.letters")}>
      <Setting label={t("settings.undoSend")} note={t("settings.undoSend.note")}>
        <Select
          label={t("settings.undoSend")}
          value={String(settings().undoSendSeconds)}
          onChange={(value) => set({ undoSendSeconds: Number(value) })}
          options={[0, 5, 10, 20, 30].map((n) => ({
            value: String(n),
            title: n ? t("settings.seconds", { count: n }) : t("settings.off"),
          }))}
        />
      </Setting>
      <Setting label={t("settings.screener")} note={t("settings.screener.note")}>
        <Switch
          label={t("settings.screener")}
          checked={settings().screener}
          onChange={(screener) => set({ screener })}
        />
      </Setting>
      <Setting label={t("settings.images")} note={t("settings.images.note")}>
        <Switch
          label={t("settings.images")}
          checked={settings().remoteImages}
          onChange={(remoteImages) => set({ remoteImages })}
        />
      </Setting>
      <If when={settings().remoteImages}>
        <Setting label={t("settings.gravatar")} note={t("settings.gravatar.note")}>
          <Switch
            label={t("settings.gravatar")}
            checked={settings().gravatar}
            onChange={(gravatar) => set({ gravatar })}
          />
        </Setting>
      </If>
    </Group>
  );
}

/** So many of them show at first, and so many more every time. */
const FEW = 5;
const MORE = 20;

/** The senders the user wants to hear from first, or not at all, for whoever thinks better of it. */
function Senders(props: { of: "priority" | "blocked" }) {
  const them = computed(() => (loads(), engine.senders(props.of)));
  const shown = signal(FEW);
  const rest = () => them().length - shown();
  const back = (one: Contact) => {
    if (props.of === "priority") return prioritize(one.address, false);
    attempt(() => engine.welcome(one.address), spaced(t("said.welcome", { name: nameOf(one) })));
  };
  return (
    <If when={them().length}>
      <Group title={t(`settings.${props.of}`)} note={t(`settings.${props.of}.note`)}>
        <Each of={them().slice(0, shown())} key={({ address }) => address}>
          {(one) => (
            <Setting label={nameOf(one())} note={one().name ? one().address : undefined}>
              <Button small label={t(`settings.${props.of}.back`)} of={nameOf(one())} onPress={() => back(one())} />
            </Setting>
          )}
        </Each>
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
    </If>
  );
}
