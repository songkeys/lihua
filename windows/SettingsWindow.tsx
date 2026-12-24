import { Clipboard, Scroll, signal, Text, View } from "nsh";
import { AlertDialog } from "nsh/base";
import { Menu, Window } from "nsh/desktop";
import { type TranslationKey, t } from "nsh/i18n";
import { person } from "../src/letters";
import { accounts, agents, attempt, mailbox, removeAccount, settings } from "../src/mail";
import { type Account, type Agent, engine, type Level, type Settings } from "../src/native";
import {
  type Appearance,
  appearance,
  atLogin,
  type Language,
  language,
  readAtLogin,
  setAppearance,
  setAtLogin,
  setLanguage,
} from "../src/prefs";
import { ago, trouble } from "../src/text";
import { type Section, section, settingsOpen, signingIn } from "../src/windows";
import { Button, IconButton } from "../ui/Button";
import { Field, Group, Setting } from "../ui/Form";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { Key } from "../ui/Key";
import { Select } from "../ui/Select";
import { Switch } from "../ui/Switch";
import { complain, toast } from "../ui/Toast";

const sections: Record<Section, IconName> = {
  general: "settings",
  accounts: "mail",
  agents: "bot",
  shortcuts: "keyboard",
};

/** What agents may do is a matter of the mailbox, once there is one. */
const listed = () => (Object.keys(sections) as Section[]).filter((id) => id !== "agents" || mailbox());

export function SettingsWindow() {
  return (
    <Window
      id="settings"
      open={settingsOpen()}
      onOpenChange={(e) => settingsOpen.set(e.open)}
      title={t("settings")}
      titleBar={{ style: "hidden", height: 52, controlsOffset: { x: 20, y: 19 } }}
      defaultSize={{ width: 760, height: 640 }}
      minSize={{ width: 680, height: 440 }}
      backdrop="sidebar"
    >
      <View class="flex-1 flex-row bg-glass">
        <View class="w-[184px] shrink-0 gap-0.5 px-2.5 pt-[52px]" desktop={{ windowDrag: true }}>
          <Each of={listed()}>
            {(id) => {
              const on = () => section() === id();
              return (
                <View
                  role="tab"
                  accessibilityLabel={t(`settings.${id()}`)}
                  accessibilityState={{ selected: on() }}
                  onPress={() => section.set(id())}
                  class={`h-[30px] flex-row items-center gap-2.5 rounded-[8px] px-2.5 ${on() ? "bg-glass-selected" : "hover:bg-glass-hover"}`}
                >
                  <Icon name={sections[id()]} class={on() ? "tint-foreground" : ""} />
                  <Text class={`text-sm text-foreground ${on() ? "font-medium" : ""}`}>{t(`settings.${id()}`)}</Text>
                </View>
              );
            }}
          </Each>
        </View>
        <View class="min-w-0 flex-1 py-2 pr-2">
          <View class="flex-1 overflow-hidden rounded-[14px] bg-background shadow-sm ring-1 ring-border">
            <View class="h-[52px] shrink-0 justify-center px-7" desktop={{ windowDrag: true }}>
              <Text class="font-letter text-xl font-semibold text-foreground">{t(`settings.${section()}`)}</Text>
            </View>
            <Scroll class="flex-1" contentClass="gap-6 px-7 pt-2 pb-8" fadingEdgeLength={{ start: 10, end: 24 }}>
              {(() => {
                switch (section()) {
                  case "general":
                    return <General />;
                  case "accounts":
                    return <Accounts />;
                  case "agents":
                    return <Agents />;
                  case "shortcuts":
                    return <Shortcuts />;
                }
              })()}
            </Scroll>
          </View>
        </View>
      </View>
    </Window>
  );
}

const change = (what: Partial<Settings>) => attempt(() => engine.setSettings({ ...settings(), ...what }));

function General() {
  void readAtLogin();
  return (
    <>
      <Group>
        <Setting label={t("settings.appearance")}>
          <Select<Appearance>
            label={t("settings.appearance")}
            value={appearance()}
            onChange={setAppearance}
            options={[
              { value: "system", title: t("settings.system") },
              { value: "light", title: t("settings.light") },
              { value: "dark", title: t("settings.dark") },
            ]}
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
        <Setting label={t("settings.login")} note={t("settings.login.note")}>
          <Switch label={t("settings.login")} checked={atLogin()} onChange={setAtLogin} />
        </Setting>
      </Group>
      <If when={mailbox()}>
        <Letters />
      </If>
    </>
  );
}

/** Settings the engine keeps with the mail. */
function Letters() {
  return (
    <Group>
      <Setting label={t("settings.undoSend")} note={t("settings.undoSend.note")}>
        <Select
          label={t("settings.undoSend")}
          value={String(settings().undoSendSeconds)}
          onChange={(value) => change({ undoSendSeconds: Number(value) })}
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
          onChange={(screener) => change({ screener })}
        />
      </Setting>
      <Setting label={t("settings.images")} note={t("settings.images.note")}>
        <Switch
          label={t("settings.images")}
          checked={settings().remoteImages}
          onChange={(remoteImages) => change({ remoteImages })}
        />
      </Setting>
    </Group>
  );
}

const levels = (): { value: Level; title: string }[] =>
  (["off", "read", "triage", "draft", "send"] as const).map((level) => ({ value: level, title: t(`level.${level}`) }));

function Accounts() {
  return (
    <View class="gap-3">
      <Each of={accounts()} key={(account) => account.id}>
        {(account) => <AccountCard account={account()} />}
      </Each>
      <View class="mt-1 flex-row">
        <Button icon="plus" label={t("account.add…")} onPress={() => signingIn.set({ account: null })} />
      </View>
    </View>
  );
}

/** One account: a line where there are several, until it is pressed. */
function AccountCard(props: { account: Account }) {
  const account = () => props.account;
  const open = signal(accounts().length === 1);
  const edit = (what: Partial<Account>) => attempt(() => engine.updateAccount({ ...account(), ...what }));
  const colors = [0, 1, 2, 3, 4, 5];
  return (
    <Group note={account().error ? trouble(account().error!) : undefined}>
      <View
        role="button"
        accessibilityLabel={account().email}
        accessibilityState={{ expanded: open() }}
        onPress={() => open.update((on) => !on)}
      >
        <Setting
          label={account().email}
          note={account().server ? undefined : t("account.local")}
          lead={<View class={`size-2.5 rounded-full bg-account-${account().color + 1}`} />}
        >
          <Icon name={open() ? "chevron-down" : "chevron-right"} class="size-3.5 tint-faint" />
        </Setting>
      </View>
      <If when={open()}>
        <View class="border-t border-border">
          <Setting label={t("account.label")}>
            <Field
              label={t("account.label")}
              value={account().label}
              onChange={(label) => edit({ label })}
              class="w-56"
            />
          </Setting>
          <Setting label={t("account.name")}>
            <Field label={t("account.name")} value={account().name} onChange={(name) => edit({ name })} class="w-56" />
          </Setting>
          <Aliases of={account()} onChange={(aliases) => edit({ aliases })} />
          <Setting label={t("account.color")}>
            <View class="flex-row gap-2">
              <Each of={colors}>
                {(color) => (
                  <View
                    role="radio"
                    accessibilityLabel={`${t("account.color")} ${color() + 1}`}
                    accessibilityState={{ checked: account().color === color() }}
                    onPress={() => edit({ color: color() })}
                    class={`size-5 items-center justify-center rounded-full bg-account-${color() + 1} ${account().color === color() ? "ring-2 ring-foreground/60" : ""}`}
                  />
                )}
              </Each>
            </View>
          </Setting>
          <Setting label={t("account.signature")}>
            <Field
              multiline
              label={t("account.signature")}
              value={account().signature}
              onChange={(signature) => edit({ signature })}
              class="w-56"
            />
          </Setting>
          <Setting label={t("account.agents")} note={t("account.agents.note")}>
            <Select
              label={t("account.agents")}
              value={account().agentLevel}
              // Sending is as far as anything goes, so allowing it limits nothing.
              options={[...levels().slice(0, -1), { value: "send", title: t("account.agents.none") }]}
              onChange={(agentLevel) => edit({ agentLevel })}
            />
          </Setting>
          <View class="flex-row justify-end gap-2 border-t border-border py-2.5">
            <If when={account().server}>
              <Button label={t("signin.again…")} onPress={() => signingIn.set({ account: account() })} />
            </If>
            <Button kind="danger" label={t("account.remove…")} onPress={() => void askToRemove(account())} />
          </View>
        </View>
      </If>
    </Group>
  );
}

/** The other addresses of an account, one on each line. */
function Aliases(props: { of: Account; onChange: (aliases: string[]) => void }) {
  const typed = signal<string | null>(null);
  const lines = () => (typed() ?? "").split("\n").filter((line) => line.trim());
  const stray = () => lines().find((line) => !person(line));
  const change = (text: string) => {
    typed.set(text);
    if (!stray()) props.onChange(lines().map((line) => person(line)!.address));
  };
  const leave = () => {
    if (stray()) complain(t("recipient.unknown", { text: stray()!.trim() }));
    else typed.set(null);
  };
  return (
    <Setting label={t("account.aliases")} note={t("account.aliases.note")}>
      <Field
        multiline
        label={t("account.aliases")}
        value={typed() ?? props.of.aliases.join("\n")}
        placeholder={t("account.aliases.each")}
        onChange={change}
        onBlur={leave}
        class="w-56"
      />
    </Setting>
  );
}

async function askToRemove(account: Account) {
  const { action } = await AlertDialog.show({
    title: t("account.remove.title", { email: account.email }),
    description: t("account.remove.note"),
    actions: [
      { label: t("cancel"), role: "cancel", id: "cancel" },
      { label: t("account.remove"), role: "destructive", id: "remove" },
    ],
  });
  if (action === "remove") removeAccount(account.id);
}

function Agents() {
  return (
    <>
      <Group>
        <Setting label={t("agents.on")} note={t("agents.on.note")}>
          <Switch label={t("agents.on")} checked={settings().agents} onChange={(on) => change({ agents: on })} />
        </Setting>
        <Setting label={t("agents.level")} note={t(`level.${settings().agentLevel}.note`)}>
          <Select
            label={t("agents.level")}
            value={settings().agentLevel}
            disabled={!settings().agents}
            options={levels().slice(1)}
            onChange={(agentLevel) => change({ agentLevel })}
          />
        </Setting>
      </Group>
      <If when={agents().length}>
        <Group title={t("agents.known")}>
          <Each of={agents()} key={(agent) => agent.name}>
            {(agent) => <AgentRow agent={agent()} />}
          </Each>
        </Group>
      </If>
      <Group title={t("agents.connect")} note={t("agents.connect.note")}>
        <LihuaCommand />
        <Command label={t("agents.skill")} command="lihua skill install" />
        <Command label={t("agents.mcp")} command="claude mcp add lihua -- lihua mcp" />
      </Group>
    </>
  );
}

/** The command agents work through. Whoever runs the app from its source builds it themselves. */
function LihuaCommand() {
  const installed = signal(engine.command());
  const install = () =>
    attempt(() => {
      engine.installCommand();
      installed.set(true);
    });
  return (
    <If
      when={installed() !== null}
      else={<Command label={t("agents.command")} command="cargo install --path crates/lihua-cli" />}
    >
      <Setting label={t("agents.command")} note={t("agents.command.note")}>
        <If when={installed()} else={<Button label={t("agents.install")} onPress={install} />}>
          <View class="flex-row items-center gap-1.5">
            <Icon name="check" class="size-3.5 tint-done" />
            <Text class="text-sm text-muted-foreground">{t("agents.installed")}</Text>
          </View>
        </If>
      </Setting>
    </If>
  );
}

function AgentRow(props: { agent: Agent }) {
  const agent = () => props.agent;
  return (
    <Setting
      label={agent().name}
      note={t("agents.seen", { ago: ago(agent().lastSeen), count: agent().recent })}
      lead={<Icon name="bot" class="tint-agent" />}
    >
      <Select
        label={agent().name}
        value={agent().level}
        options={levels()}
        onChange={(level) => attempt(() => engine.agentLevel(agent().name, level))}
      />
      <IconButton
        icon="ellipsis"
        label={t("act.more")}
        onPress={() =>
          void Menu.popup([
            { label: t("agents.forget"), onSelect: () => attempt(() => engine.forgetAgent(agent().name)) },
          ])
        }
      />
    </Setting>
  );
}

function Command(props: { label: string; command: string }) {
  return (
    <Setting label={props.label}>
      <View
        role="button"
        accessibilityLabel={props.command}
        onPress={() => {
          void Clipboard.writeText(props.command);
          toast(t("said.copied", { code: props.command }), undefined, 2500);
        }}
        class="h-7 flex-row items-center gap-2 rounded-[8px] border border-border bg-well px-2.5 hover:bg-press"
      >
        <Text class="font-mono text-xs text-foreground">{props.command}</Text>
        <Icon name="copy" class="size-3 tint-faint" />
      </View>
    </Setting>
  );
}

/** What a key does, and the way to do it on a touchpad. */
const shortcuts: [string, TranslationKey, TranslationKey?][][] = [
  [
    ["j", "keys.next"],
    ["k", "keys.previous"],
    ["space", "keys.on"],
    ["e", "act.done", "keys.right"],
    ["h", "act.later", "keys.left"],
    ["z", "undo"],
    ["p", "act.pin"],
    ["u", "act.unread"],
    ["backspace", "act.trash"],
    ["shift+j", "keys.several"],
    ["y", "keys.welcome"],
    ["n", "keys.block"],
  ],
  [
    ["r", "act.reply"],
    ["shift+r", "act.replyAll"],
    ["f", "act.forward"],
    ["mod+n", "compose"],
    ["mod+enter", "keys.send"],
    ["mod+shift+enter", "keys.sendDone"],
  ],
  [
    ["1", "page.inbox"],
    ["2", "page.later"],
    ["3", "page.done"],
    ["4", "page.screener"],
    ["m", "keys.machines"],
    ["a", "page.activity"],
    ["/", "search"],
    ["mod+shift+n", "fetch"],
    ["mod+k", "palette"],
  ],
];

const Shortcuts = () => (
  <Each of={shortcuts}>
    {(group) => (
      <Group>
        <Each of={group()}>
          {(entry) => (
            <View class="h-9 flex-row items-center border-t border-border first:border-t-0">
              <Text class="flex-1 text-sm text-foreground">{t(entry()[1])}</Text>
              <If when={entry()[2]}>
                <Text class="mr-2.5 text-xs text-faint">{t(entry()[2]!)}</Text>
              </If>
              <Key shortcut={entry()[0]} />
            </View>
          )}
        </Each>
      </Group>
    )}
  </Each>
);
