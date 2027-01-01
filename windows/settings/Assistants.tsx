import { announce, effect, type JSX, signal, Text, View, type ViewRef } from "nsh";
import { Radio, RadioGroup } from "nsh/base";
import { t } from "nsh/i18n";
import { reach } from "../../src/assistants";
import { letIn } from "../../src/devices";
import { copying } from "../../src/files";
import { agents, attempt, cutOff, following, mailbox, set, settings } from "../../src/mail";
import { type Agent, engine, type Level } from "../../src/native";
import { moveMail } from "../../src/signin";
import { ago, assistant, hostOf, lastUsed } from "../../src/text";
import { Button, IconButton } from "../../ui/Button";
import { focus } from "../../ui/focus";
import { Field, Group, Setting } from "../../ui/Form";
import { Icon } from "../../ui/Icon";
import { Lead } from "../../ui/Lead";
import { MenuButton } from "../../ui/Menu";
import { Select } from "../../ui/Select";
import { Switch } from "../../ui/Switch";
import { touch } from "../../ui/touch";

/** How far an assistant may go. Each step takes in those before it. */
export const levels = (): { value: Level; title: string }[] =>
  (["off", "read", "triage", "draft", "send"] as const).map((level) => ({ value: level, title: t(`level.${level}`) }));

export const Assistants = () => (
  <If
    when={reach()}
    else={
      <View class="gap-4">
        <Text class="text-base text-muted-foreground">{t("agents.away")}</Text>
        <Button label={t("devices.move…")} onPress={moveMail} class="self-start" />
      </View>
    }
  >
    <InReach />
  </If>
);

function InReach() {
  const title = () => t(agents().length ? "agents.level.new" : "agents.level");
  return (
    <>
      <View>
        <Text class="pb-4 text-base text-muted-foreground">{t("agents.about")}</Text>
        <View class="border-t border-border">
          <Setting label={t("agents.on")} note={t("agents.on.note")}>
            <Switch label={t("agents.on")} checked={settings().agents} onChange={(on) => set({ agents: on })} />
          </Setting>
        </View>
      </View>
      <If when={settings().agents}>
        <If when={agents().length}>
          <Group title={t("agents.known")} note={mailbox() === "sample" ? t("agents.known.sample") : undefined}>
            <Each of={agents()} key={(agent) => agent.name}>
              {(agent) => <Known agent={agent()} />}
            </Each>
          </Group>
        </If>
        <Group title={title()}>
          <Levels label={title()} value={settings().agentLevel} onChange={(agentLevel) => set({ agentLevel })} />
        </Group>
        {/* On a phone there is nothing to be connected with. */}
        <If when={!touch}>
          <Group title={t("agents.connect")} note={t("agents.connect.note")}>
            <Connect />
          </Group>
        </If>
        <If when={cutOff() ? null : following()}>{(server) => <OnTheServer at={server().server} />}</If>
      </If>
    </>
  );
}

/** The levels with what each of them means, one of them chosen. */
function Levels(props: { label: string; value: Level; onChange: (level: Level) => void }) {
  return (
    <RadioGroup axis="vertical" accessibilityLabel={props.label} class="-mx-3">
      <Each of={["read", "triage", "draft", "send"] as const}>
        {(level) => (
          <Radio
            checked={props.value === level()}
            onChange={() => props.onChange(level())}
            class={`group flex-row gap-3.5 rounded-[10px] px-3 py-2.5 transition-colors duration-120 hover:bg-hover active:bg-press ${focus}`}
          >
            <Lead class="text-base">
              <View class="size-[18px] rounded-full border-[1.5px] border-muted-foreground group-checked:border-[5.5px] group-checked:border-primary" />
            </Lead>
            <View class="min-w-0 flex-1 gap-0.5">
              <Text class="text-base text-foreground">{t(`level.${level()}`)}</Text>
              <Text class="text-sm text-faint group-hover:text-muted-foreground group-active:text-foreground">
                {t(`level.${level()}.note`)}
              </Text>
            </View>
          </Radio>
        )}
      </Each>
    </RadioGroup>
  );
}

/** An assistant that has been here or was let in, and how far this one may go. */
function Known(props: { agent: Agent }) {
  const agent = () => props.agent;
  const name = () => assistant(agent().name);
  const forget = () => attempt(() => engine.forgetAgent(agent().name));
  const seen = () => {
    const { lastSeen, recent } = agent();
    if (lastSeen === null) return t("agents.unseen");
    return t(recent ? "agents.seen.changes" : "agents.seen", { ago: ago(lastSeen), count: recent });
  };
  return (
    <Setting label={name()} note={seen()}>
      <Select
        label={name()}
        value={agent().level}
        options={levels()}
        onChange={(level) => attempt(() => engine.agentLevel(agent().name, level))}
      />
      <MenuButton items={() => [[{ label: t("agents.forget"), icon: "x", onSelect: forget }]]}>
        {(open) => <IconButton small icon="ellipsis" label={t("act.more")} of={name()} on={open()} />}
      </MenuButton>
    </Setting>
  );
}

/** What it takes for an assistant to come here, one step after the other. */
function Connect() {
  const command = signal(engine.command());
  const install = () =>
    attempt(() => {
      engine.installCommand();
      command.set(engine.command());
    });
  return (
    <>
      <Step at={1} label={t("agents.command")} note={t(command() ? "agents.command.note" : "agents.command.build")}>
        <If
          when={command()}
          else={
            <>
              <Line of="cargo install --path crates/lihua-cli" />
              <Line of="lihua skill install" />
            </>
          }
        >
          <If
            when={command()!.installed}
            else={<Button label={t("agents.install")} onPress={install} class="self-start" />}
          >
            <View class="flex-row items-center gap-1.5">
              <Icon name="check" class="tint-done" />
              <Text class="text-sm text-foreground">{t("agents.installed")}</Text>
            </View>
          </If>
        </If>
      </Step>
      <Step at={2} label={t("agents.ask")} note={t("agents.ask.note")} />
      <Text class="border-t border-border pt-4 text-sm text-faint select-text">
        {command()?.installed === false
          ? t("agents.mcp.first")
          : t("agents.mcp", { command: `${command()?.path ?? "lihua"} mcp` })}
      </Text>
    </>
  );
}

function Step(props: { at: number; label: string; note: string; children?: JSX.Element }) {
  return (
    <View class="flex-row gap-3.5 border-t border-border py-4 first:border-t-0">
      <Lead class="text-base">
        <View class="size-[22px] items-center justify-center rounded-full bg-press">
          <Text allowFontScaling={false} class="text-xs font-semibold text-foreground">
            {props.at}
          </Text>
        </View>
      </Lead>
      <View class="min-w-0 flex-1 gap-2.5">
        <View class="gap-0.5">
          <Text class="text-base text-foreground">{props.label}</Text>
          <Text class="text-sm text-faint">{props.note}</Text>
        </View>
        {props.children}
      </View>
    </View>
  );
}

/** A line to copy, which says so in its own place. */
function Line(props: { of: string; label?: string }) {
  const { copied, copy } = copying(() => props.of);
  return (
    <View
      role="button"
      accessibilityLabel={`${t("agents.copy")} ${props.label ?? props.of}`}
      onPress={copy}
      class={`min-h-10 flex-row items-center gap-3 rounded-[10px] border border-border bg-well py-2 pr-3 pl-3.5 transition-colors duration-120 hover:bg-well/60 ${focus}`}
    >
      <Text class="min-w-0 flex-1 font-mono text-sm text-foreground">{props.of}</Text>
      {/* Room for the longer of its two words, so that the line does not break anew when it is copied. */}
      <View class="min-w-20 flex-row items-center justify-end gap-1.5">
        <Icon name={copied() ? "check" : "copy"} class={`size-3.5 ${copied() ? "tint-done" : "tint-primary"}`} />
        <Text class={`text-sm font-medium ${copied() ? "text-done" : "text-primary"}`}>
          {t(copied() ? "said.copied.quietly" : "agents.copy")}
        </Text>
      </View>
    </View>
  );
}

/** Assistants that work on the server itself, wherever they run, and need none of the user's devices. */
function OnTheServer(props: { at: string }) {
  const tokens = letIn();
  const name = signal("");
  const picked = signal<Level | null>(null);
  /** One that is known already goes on as it may, unless another level is picked. A token that lets it do nothing is none. */
  const level = () => {
    const known = agents().find((agent) => agent.name === name().trim().toLowerCase());
    const usual = known?.level ?? settings().agentLevel;
    return picked() ?? (usual === "off" ? "read" : usual);
  };
  const made = signal<{ name: string; id: string; token: string } | null>(null);
  const make = async () => {
    const [of, may] = [name().trim(), level()];
    if (!of) return;
    name.set("");
    const token = await tokens.add(of, may);
    if (!token) return name.set(of);
    picked.set(null);
    made.set({ name: of, ...token });
  };
  /** What was made, until it is taken back. */
  const good = () => (tokens.agents().some((token) => token.id === made()?.id) ? made() : null);
  return (
    <>
      <Group title={t("agents.direct")} note={t("agents.direct.note", { host: hostOf(props.at) })}>
        <Each of={tokens.agents()} key={(token) => token.id}>
          {(token) => (
            <Setting label={token().name} note={lastUsed(token().used)}>
              <Button
                small
                label={t("devices.remove…")}
                of={token().name}
                onPress={() => void tokens.remove(token())}
              />
            </Setting>
          )}
        </Each>
        <Setting label={t("agents.direct.new")}>
          <Field
            label={t("agents.direct.name")}
            placeholder={t("agents.direct.name")}
            value={name()}
            onChange={name.set}
            onSubmit={() => void make()}
            class="w-52 grow"
          />
          <Select label={t("agents.direct.may")} value={level()} options={levels().slice(1)} onChange={picked.set} />
          <Button label={t("agents.direct.make")} disabled={!name().trim()} onPress={() => void make()} />
        </Setting>
      </Group>
      <If when={good()}>{(made) => <NewToken of={made().name} token={made().token} at={props.at} />}</If>
    </>
  );
}

/** A token that was made just now, and what to do with it. The server does not show it again. */
function NewToken(props: { of: string; token: string; at: string }) {
  let place!: ViewRef;
  // It comes at the foot of the page, below what is in view, and there the page fades out.
  effect(() => {
    place.reveal({ vertical: "nearest" });
    announce(t("agents.direct.made", { name: props.of }));
  });
  const Labeled = (line: { label: string; of: string }) => (
    <View class="gap-1.5">
      <Text class="text-sm text-foreground">{line.label}</Text>
      <Line label={line.label} of={line.of} />
    </View>
  );
  return (
    <View ref={place} class="-mb-8 pb-8">
      <Group title={t("agents.direct.made", { name: props.of })} note={t("agents.direct.once")}>
        <View class="gap-4 pt-1">
          <Labeled
            label="Claude Code"
            of={`claude mcp add --transport http lihua ${props.at}mcp --header "Authorization: Bearer ${props.token}"`}
          />
          <Labeled label={t("agents.direct.address")} of={`${props.at}mcp`} />
          <Labeled label={t("agents.direct.token")} of={props.token} />
        </View>
      </Group>
    </View>
  );
}
