import { type JSX, keyboardFrame, platform, Scroll, Text, View, windowSize } from "nsh";
import { Dialog, Tab, Tabs } from "nsh/base";
import { Window } from "nsh/desktop";
import { t } from "nsh/i18n";
import { Hold } from "../components/Hold";
import { Notices } from "../components/Notices";
import { Sheet } from "../components/Paper";
import { clear, column, small, under } from "../src/desk";
import { developing } from "../src/devtools";
import { mailbox } from "../src/mail";
import { version } from "../src/updates";
import { closeSettings, inSettings, type Section, section, settingsOpen } from "../src/windows";
import { IconButton } from "../ui/Button";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { Toaster } from "../ui/Toast";
import { touch } from "../ui/touch";
import { Accounts } from "./settings/Accounts";
import { Assistants } from "./settings/Assistants";
import { Devices } from "./settings/Devices";
import { Devtools } from "./settings/Devtools";
import { General } from "./settings/General";
import { Senders } from "./settings/Senders";
import { Shortcuts } from "./settings/Shortcuts";
import { Signatures } from "./settings/Signatures";
import { Swipes } from "./settings/Swipes";
import { Version } from "./settings/Version";

export const sections: Record<Section, [IconName, () => JSX.Element]> = {
  general: ["settings", General],
  accounts: ["mail", Accounts],
  senders: ["user-round-check", Senders],
  signatures: ["signature", Signatures],
  devices: ["monitor-smartphone", Devices],
  agents: ["bot", Assistants],
  swipes: ["move-horizontal", Swipes],
  shortcuts: ["keyboard", Shortcuts],
  devtools: ["wrench", Devtools],
};

/**
 * Who may write and what agents may do is a matter of the mailbox, once there is one, and only the user's own can be on
 * other devices. A phone has no keys to choose.
 */
export const listed = () =>
  (Object.keys(sections) as Section[]).filter((id) => {
    if (id === "senders" || id === "agents") return mailbox();
    if (id === "devices") return mailbox() === "own";
    if (id === "devtools") return developing;
    return id !== "shortcuts" || !small();
  });

/** The same desk, with a sheet on it that says how things are to be. */
export function SettingsWindow() {
  /** On a Mac the buttons of the window are over the sections, elsewhere over the sheet. */
  const mac = platform.os === "macos";
  return (
    <Window
      id="settings"
      open={settingsOpen()}
      onOpenChange={(e) => settingsOpen.set(e.open)}
      title={t("settings")}
      titleBar={{ style: "hidden", ...(mac ? { height: 64, controlsOffset: { x: 24, y: 25 } } : { height: 44 }) }}
      defaultSize={{ width: 840, height: 720 }}
      minSize={{ width: 680, height: 500 }}
    >
      <Sections class={mac ? "pt-5" : "pt-11"} over={mac ? <View class="h-11" /> : undefined} />
      <Notices />
    </Window>
  );
}

/** On a tablet, which has no other windows, it lies over the mail. */
export function SettingsCard() {
  /** In the middle of what the keys leave free. */
  const place = () => {
    const { width, height } = windowSize();
    const room = height - keyboardFrame().height;
    const tall = Math.min(room - 2 * Math.max(clear(), under()) - 12, 720);
    return {
      width: Math.min(width - 48 - 2 * (column()?.width ?? 0), 800),
      height: tall,
      marginTop: (room - tall) / 2,
    };
  };
  return (
    <Dialog
      open={settingsOpen()}
      animation="fade"
      onOpenChange={(e) => !e.open && closeSettings()}
      accessibilityLabel={t("settings")}
      android={{ statusBarTranslucent: true }}
      backdropClass="bg-scrim"
      class="mx-auto overflow-hidden rounded-[26px] shadow-2xl ring-1 ring-border"
      style={place()}
    >
      <Sections
        class="pt-5"
        over={<IconButton icon="x" label={t("close")} onPress={closeSettings} class="-mt-2 mb-2 ml-1.5" />}
      />
    </Dialog>
  );
}

/** All sections, with the way out over them where the window has none, and beside them the one that is open. */
const Sections = (props: { class: string; over?: JSX.Element }) => (
  <View class={`flex-1 flex-row bg-desk pr-5 pb-5 ${props.class}`} desktop={{ windowDrag: true }}>
    <View class="w-[208px] shrink-0 px-3">
      {props.over}
      <Tabs
        orientation="vertical"
        accessibilityLabel={t("settings")}
        class="gap-1"
        indicatorClass="inset-x-0 rounded-full border border-glass-edge bg-glass shadow-xs ring-1 ring-border"
      >
        <Each of={listed()}>
          {(id) => (
            <Tab
              selected={section() === id()}
              onPress={() => section.set(id())}
              class={`group ${touch ? "min-h-11" : "min-h-10"} flex-row items-center gap-3 rounded-full px-4 py-2 ${focus}`}
            >
              <Icon name={sections[id()][0]} class="size-[18px] group-selected:tint-foreground" />
              <Text class="min-w-0 flex-1 text-base text-muted-foreground group-selected:text-foreground">
                {t(`settings.${id()}`)}
              </Text>
            </Tab>
          )}
        </Each>
      </Tabs>
      <If when={version}>
        <View class="flex-1" />
        <Version />
      </If>
    </View>
    <Sheet class="min-w-0 flex-1 overflow-hidden">{Page(section())}</Sheet>
    <If when={inSettings()}>
      <Toaster class="right-5 bottom-9 left-[208px] px-7" />
    </If>
    <Hold />
  </View>
);

/** One section. Each is seen from its top. */
function Page(id: Section) {
  const [, Settings] = sections[id];
  return (
    <Scroll
      class="flex-1"
      contentClass="gap-9 px-10 pt-9 pb-16 text-pretty"
      fadingEdgeLength={{ start: 20, end: 28 }}
      keyboardDismissMode="on-drag"
      keyboardShouldPersistTaps="handled"
    >
      <Text role="header" class="-mb-5 text-2xl font-semibold tracking-[-0.01em] text-foreground">
        {t(`settings.${id}`)}
      </Text>
      <Settings />
    </Scroll>
  );
}
