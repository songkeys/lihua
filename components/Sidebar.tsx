import { Text, View } from "nsh";
import { t } from "nsh/i18n";
import { stuck } from "../src/letters";
import {
  account,
  accounts,
  counts,
  go,
  onlyAccount,
  page,
  type Page,
  query,
  settings,
  unfinished,
  waiting,
} from "../src/mail";
import { openSettings } from "../src/windows";
import { IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { Tip } from "../ui/Tip";
import { Status } from "./Status";

const row =
  "h-[30px] flex-row items-center gap-2.5 rounded-[8px] px-2.5 transition-colors duration-120 hover:bg-glass-hover active:bg-glass-selected focus-visible:ring-2 focus-visible:ring-ring";

function Item(props: {
  page: Page;
  icon: IconName;
  label: string;
  count?: number;
  strong?: boolean;
  bad?: boolean;
  shortcut?: string;
}) {
  const on = () => page() === props.page && query() === null;
  return (
    <View
      role="button"
      accessibilityLabel={props.label}
      accessibilityState={{ selected: on() }}
      onPress={() => go(props.page)}
      tooltip={props.shortcut ? <Tip label={props.label} shortcut={props.shortcut} /> : undefined}
      class={`${row} ${on() ? "bg-glass-selected hover:bg-glass-selected" : ""}`}
    >
      <Icon name={props.icon} class={on() ? "tint-foreground" : ""} />
      <Text class={`flex-1 text-sm ${on() ? "font-medium text-foreground" : "text-foreground/85"}`}>{props.label}</Text>
      <If when={props.count}>
        <Text
          class={`text-xs ${props.bad ? "font-medium text-destructive" : props.strong ? "font-medium text-foreground" : "text-muted-foreground"}`}
        >
          {props.count}
        </Text>
      </If>
    </View>
  );
}

export function Sidebar() {
  return (
    <View class="w-[212px] shrink-0 px-2.5 pb-2.5" desktop={{ windowDrag: true }}>
      <View class="h-[52px]" />
      <View class="gap-0.5" role="navigation" accessibilityLabel={t("sidebar")}>
        <Item page="inbox" icon="inbox" label={t("page.inbox")} count={counts().unread} strong shortcut="1" />
        <Item page="later" icon="clock" label={t("page.later")} count={counts().later} shortcut="2" />
        <Item page="done" icon="circle-check" label={t("page.done")} shortcut="3" />
      </View>
      <View class="mt-4 gap-0.5">
        <If when={settings().screener}>
          <Item
            page="screener"
            icon="user-round-plus"
            label={t("page.screener")}
            count={counts().screener}
            strong
            shortcut="4"
          />
        </If>
        <Item
          page="drafts"
          icon="file-pen"
          label={t("page.drafts")}
          count={unfinished().length}
          bad={unfinished().some(stuck)}
        />
        <Item page="sent" icon="send" label={t("page.sent")} />
      </View>
      <If when={accounts().length > 1}>
        <Text class="mt-6 mb-1 px-2.5 text-xs font-medium text-muted-foreground">{t("accounts")}</Text>
        <View class="gap-0.5">
          <Each of={accounts()} key={(a) => a.id}>
            {(a) => (
              <View
                role="button"
                accessibilityLabel={a().label}
                accessibilityState={{ selected: account() === a().id }}
                onPress={() => onlyAccount(a().id)}
                class={`${row} ${account() === a().id ? "bg-glass-selected hover:bg-glass-selected" : ""}`}
              >
                <View class="size-4 items-center justify-center">
                  <View class={`size-2 rounded-full bg-account-${a().color + 1}`} />
                </View>
                <Text class="truncate flex-1 text-sm text-foreground/85">{a().label}</Text>
                <If when={a().error}>
                  <Icon name="circle-alert" class="size-3.5 tint-destructive" />
                </If>
              </View>
            )}
          </Each>
        </View>
      </If>
      <View class="flex-1" />
      <Status />
      <View class="flex-row items-center gap-1">
        <View
          role="button"
          accessibilityLabel={t("agents")}
          accessibilityState={{ selected: page() === "activity" }}
          onPress={() => go("activity")}
          tooltip={<Tip label={t("page.activity")} shortcut="a" />}
          class={`${row} flex-1 ${page() === "activity" ? "bg-glass-selected hover:bg-glass-selected" : ""}`}
        >
          <Icon name="bot" class={settings().agents ? "tint-agent" : "tint-faint"} />
          <Text class="flex-1 text-sm text-foreground/85">{t("agents")}</Text>
          <If when={settings().agents} else={<Text class="text-xs text-muted-foreground">{t("agents.off")}</Text>}>
            <If when={waiting().length}>
              <Text class="text-xs font-medium text-agent">{waiting().length}</Text>
            </If>
          </If>
        </View>
        <IconButton icon="settings" label={t("settings")} shortcut="mod+," onPress={() => openSettings()} />
      </View>
    </View>
  );
}
