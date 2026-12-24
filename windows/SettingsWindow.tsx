import { Clipboard, effect, Scroll, signal, Text, View, type ViewRef } from "nsh";
import { Radio, RadioGroup, Tab, Tabs } from "nsh/base";
import { Menu, Window } from "nsh/desktop";
import { type TranslationKey, t } from "nsh/i18n";
import { copyQuietly, letIn } from "../src/devices";
import { person } from "../src/letters";
import { accounts, agents, attempt, cutOff, following, mailbox, removeAccount, settings } from "../src/mail";
import { type Account, type Agent, engine, type Level, type Settings, type Token } from "../src/native";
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
import { ago, fullDay, hostOf, lastUsed, trouble } from "../src/text";
import { inSettings, type Section, section, settingsOpen, signingIn } from "../src/windows";
import { Button, IconButton } from "../ui/Button";
import { confirm } from "../ui/confirm";
import { Field, Group, Setting } from "../ui/Form";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { Key } from "../ui/Key";
import { Select } from "../ui/Select";
import { Switch } from "../ui/Switch";
import { complain, Toaster, toast } from "../ui/Toast";
import { Devices } from "./Devices";

const sections: Record<Section, IconName> = {
  general: "settings",
  accounts: "mail",
  devices: "monitor-smartphone",
  agents: "bot",
  shortcuts: "keyboard",
};

/** What agents may do is a matter of the mailbox, once there is one, and only the user's own can be on other devices. */
const listed = () =>
  (Object.keys(sections) as Section[]).filter((id) =>
    id === "agents" ? mailbox() : id !== "devices" || mailbox() === "own",
  );

export function SettingsWindow() {
  return (
    <Window
      id="settings"
      open={settingsOpen()}
      onOpenChange={(e) => {
        settingsOpen.set(e.open);
        inSettings.set(e.open);
      }}
      onFocusChange={(e) => e.focused && inSettings.set(true)}
      title={t("settings")}
      titleBar={{ style: "hidden", height: 52, controlsOffset: { x: 20, y: 19 } }}
      defaultSize={{ width: 760, height: 640 }}
      minSize={{ width: 680, height: 440 }}
      backdrop="sidebar"
    >
      <View class="flex-1 flex-row bg-glass">
        <View class="w-[184px] shrink-0 px-2.5 pt-[52px]" desktop={{ windowDrag: true }}>
          <Tabs
            orientation="vertical"
            accessibilityLabel={t("settings")}
            class="gap-0.5"
            indicatorClass="inset-x-0 rounded-[8px] bg-glass-selected"
          >
            <Each of={listed()}>
              {(id) => (
                <Tab
                  selected={section() === id()}
                  onPress={() => section.set(id())}
                  class="group h-[30px] flex-row items-center gap-2.5 rounded-[8px] px-2.5 hover:bg-glass-hover focus-visible:ring-2 focus-visible:ring-ring"
                >
                  <Icon name={sections[id()]} class="group-selected:tint-foreground" />
                  <Text class="text-sm text-foreground group-selected:font-medium">{t(`settings.${id()}`)}</Text>
                </Tab>
              )}
            </Each>
          </Tabs>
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
                  case "devices":
                    return <Devices />;
                  case "agents":
                    return <Agents />;
                  case "shortcuts":
                    return <Shortcuts />;
                }
              })()}
            </Scroll>
          </View>
        </View>
        <If when={inSettings()}>
          <Toaster class="right-2 bottom-4 left-[184px] px-7" />
        </If>
      </View>
    </Window>
  );
}

const change = (what: Partial<Settings>) => attempt(() => engine.setSettings(what));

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
        <Setting
          label={t("settings.login")}
          note={t(following() ? "settings.login.note.server" : "settings.login.note")}
        >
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
  const about = () => {
    const { server, reaches } = account();
    if (!server) return t("account.local");
    return reaches === null ? undefined : t("account.reaches", { day: fullDay(reaches) });
  };
  const open = signal(accounts().length === 1);
  const edit = (what: Partial<Account>) => attempt(() => engine.updateAccount(account().id, what));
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
          note={about()}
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
            <RadioGroup axis="horizontal" accessibilityLabel={t("account.color")} class="flex-row gap-2">
              <Each of={colors}>
                {(color) => (
                  <Radio
                    accessibilityLabel={`${t("account.color")} ${color() + 1}`}
                    checked={account().color === color()}
                    onChange={() => edit({ color: color() })}
                    class={`size-5 rounded-full bg-account-${color() + 1} checked:ring-2 checked:ring-foreground/60`}
                  />
                )}
              </Each>
            </RadioGroup>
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

async function askToRemove({ id, email }: Account) {
  const server = following()?.server;
  const note = server ? t("account.remove.note.server", { host: hostOf(server) }) : t("account.remove.note");
  if (await confirm(t("account.remove.title", { email }), note, t("account.remove"))) void removeAccount(id);
}

function Agents() {
  return (
    <>
      <Group>
        <Setting label={t("agents.on")} note={t(following() ? "agents.on.note.server" : "agents.on.note")}>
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
      <If when={cutOff() ? null : following()}>{(server) => <OnTheServer at={server().server} />}</If>
    </>
  );
}

/** Agents that work on the server itself, wherever they run, and need none of the user's devices. */
function OnTheServer(props: { at: string }) {
  const tokens = letIn();
  const name = signal("");
  const made = signal<{ name: string; token: string } | null>(null);
  const make = async () => {
    const of = name().trim();
    if (!of) return;
    name.set("");
    const token = await tokens.add(of);
    if (token) made.set({ name: of, token });
    else name.set(of);
  };
  return (
    <>
      <Group title={t("agents.direct")} note={t("agents.direct.note", { host: hostOf(props.at) })}>
        <Each of={tokens.agents()} key={(token) => token.id}>
          {(token) => <TokenRow token={token()} onRemove={() => void tokens.remove(token())} />}
        </Each>
        <Setting label={t("agents.direct.new")}>
          <Field
            label={t("agents.direct.name")}
            placeholder={t("agents.direct.name")}
            value={name()}
            onChange={name.set}
            onSubmit={() => void make()}
            class="w-44"
          />
          <Button label={t("agents.direct.make")} disabled={!name().trim()} onPress={() => void make()} />
        </Setting>
      </Group>
      <If when={made()}>{(made) => <NewToken of={made().name} token={made().token} at={props.at} />}</If>
    </>
  );
}

/** A token that was made just now, and what to do with it. The server does not show it again. */
function NewToken(props: { of: string; token: string; at: string }) {
  let place!: ViewRef;
  // It comes at the foot of the page, below what is in view.
  effect(() => place.reveal({ vertical: "nearest" }));
  return (
    // With some room under it, or the edge of the page would fade the last words.
    <View ref={place} class="pb-6">
      <Group title={t("agents.direct.made", { name: props.of })} note={t("agents.direct.once")}>
        <Command
          secret
          label="Claude Code"
          command={`claude mcp add --transport http lihua ${props.at}mcp --header "Authorization: Bearer ${props.token}"`}
        />
        <Command label={t("agents.direct.address")} command={`${props.at}mcp`} />
        <Command secret label={t("agents.direct.token")} command={props.token} />
      </Group>
    </View>
  );
}

function TokenRow(props: { token: Token; onRemove: () => void }) {
  const { name, used } = props.token;
  return (
    <Setting label={name} note={lastUsed(used)} lead={<Icon name="bot" class="tint-agent" />}>
      <IconButton
        icon="ellipsis"
        label={t("act.more")}
        onPress={() => void Menu.popup([{ label: t("devices.remove…"), onSelect: props.onRemove }])}
      />
    </Setting>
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

/** Something to copy. A secret is not said again when it was. */
function Command(props: { label: string; command: string; secret?: boolean }) {
  const copy = () => {
    if (props.secret) return copyQuietly(props.command);
    void Clipboard.writeText(props.command);
    toast(t("said.copied", { code: props.command }), undefined, 2500);
  };
  return (
    <Setting label={props.label}>
      <View
        role="button"
        accessibilityLabel={props.command}
        onPress={copy}
        class="h-7 max-w-[330px] flex-row items-center gap-2 rounded-[8px] border border-border bg-well px-2.5 hover:bg-press"
      >
        <Text class="min-w-0 shrink truncate font-mono text-xs text-foreground">{props.command}</Text>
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
