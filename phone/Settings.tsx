import { effect, type JSX, keyboardFrame, safeArea, Scroll, Text, untracked, View } from "nsh";
import { createNavStack, NavPage, NavStack, Sheet } from "nsh/base";
import { t } from "nsh/i18n";
import { Behind, paper } from "../components/Paper";
import { desk, pushed, sides } from "../src/desk";
import { version } from "../src/updates";
import { closeSettings, type Section, section, settingsOpen } from "../src/windows";
import { IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { Toaster } from "../ui/Toast";
import { listed, sections } from "../windows/SettingsWindow";

/** How things are to be, on a sheet of paper that comes up from below. */
export function Settings() {
  const nav = createNavStack<"all" | Section>(["all"]);
  // Asked for one section, it is open there, and the way back from it leads to all of them.
  effect(() => {
    if (settingsOpen()) untracked(() => nav.setRoutes(section() === "general" ? ["all"] : ["all", section()]));
  });
  return (
    <Sheet
      open={settingsOpen()}
      onOpenChange={(e) => !e.open && closeSettings()}
      onClose={() => section.set("general")}
      closeOnSwipe
      // Android's button goes back to the list of pages first.
      closeOnEscape={nav.routes().length === 1}
      onCancel={() => nav.pop()}
      detents={["large"]}
      backdropClass="bg-scrim"
      accessibilityLabel={t("settings")}
    >
      <View class="flex-1">
        <Behind class="bg-paper" />
        <View class={`flex-1 overflow-hidden rounded-t-[22px] shadow-2xl ${paper.white}`}>
          <NavStack state={nav} class="flex-1">
            {(route) => (
              <NavPage headerVisible={false} class="bg-paper">
                <If
                  when={route !== "all"}
                  else={
                    <Page title={t("settings")} icon="x" label={t("close")} onLeave={closeSettings}>
                      <View class="-mx-3">
                        <Each of={listed()}>{(id) => <Entry of={id()} onPress={() => nav.push(id())} />}</Each>
                      </View>
                      <If when={version}>
                        <Text class="text-sm text-muted-foreground">{t("update.version", { version: version! })}</Text>
                      </If>
                    </Page>
                  }
                >
                  <Page
                    title={t(`settings.${route as Section}`)}
                    icon="chevron-left"
                    label={t("back")}
                    onLeave={() => nav.pop()}
                  >
                    {sections[route as Section][1]()}
                  </Page>
                </If>
              </NavPage>
            )}
          </NavStack>
          <Toaster
            style={{
              left: desk().room.left,
              width: desk().room.width,
              bottom: Math.max(safeArea().bottom, keyboardFrame().height + 8),
            }}
          />
        </View>
      </View>
    </Sheet>
  );
}

/** One page of it, with the way out at its top left as on every sheet. */
function Page(props: { title: string; icon: IconName; label: string; onLeave: () => void; children: JSX.Element }) {
  return (
    // On the keyboard, a sheet goes on behind it by what is kept free at the foot of the screen.
    <View class="flex-1" style={{ ...sides(), paddingBottom: keyboardFrame().height ? safeArea().bottom : 0 }}>
      <View class="flex-row pt-2.5" style={{ paddingLeft: 10 + pushed() }}>
        <IconButton icon={props.icon} label={props.label} onPress={props.onLeave} />
      </View>
      <Scroll
        class="flex-1"
        contentClass="gap-9 px-5 pt-1 pb-[env(safe-area-inset-bottom)] text-pretty"
        fadingEdgeLength={{ start: 20, end: 28 }}
        keyboardDismissMode="on-drag"
        keyboardShouldPersistTaps="handled"
      >
        <Text
          role="header"
          maxFontSizeMultiplier={1.4}
          class="-mb-5 text-3xl font-bold tracking-[-0.022em] text-foreground"
        >
          {props.title}
        </Text>
        {props.children}
        <View class="h-4" />
      </Scroll>
    </View>
  );
}

/** A section among all of them. */
const Entry = (props: { of: Section; onPress: () => void }) => (
  <View
    role="button"
    accessibilityLabel={t(`settings.${props.of}`)}
    onPress={props.onPress}
    class="min-h-[52px] flex-row items-center gap-3.5 rounded-[14px] px-3 active:bg-press"
  >
    <Icon name={sections[props.of][0]} class="size-[21px] tint-foreground" />
    <Text class="flex-1 text-base text-foreground">{t(`settings.${props.of}`)}</Text>
    <Icon name="chevron-right" class="size-4 tint-faint" />
  </View>
);
