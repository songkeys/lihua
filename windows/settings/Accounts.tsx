import { type JSX, signal, Text, View } from "nsh";
import { Collapsible, Radio, RadioGroup } from "nsh/base";
import { t } from "nsh/i18n";
import { Haptics } from "nsh/mobile";
import { Stamp } from "../../components/Stamp";
import { reach } from "../../src/assistants";
import { choosePicture, OWN, onStamp, removePicture } from "../../src/faces";
import { person } from "../../src/letters";
import { accounts, agents, attempt, cutOff, drafts, following, glide, removeAccount, settings } from "../../src/mail";
import { type Account, engine, isMicrosoft, type Problem } from "../../src/native";
import { signIn } from "../../src/signin";
import { curable, fullDay, hostOf, offline, trouble } from "../../src/text";
import { Button, IconButton } from "../../ui/Button";
import { confirm } from "../../ui/confirm";
import { focus } from "../../ui/focus";
import { Field, Setting } from "../../ui/Form";
import { Icon } from "../../ui/Icon";
import { Lead } from "../../ui/Lead";
import { Select } from "../../ui/Select";
import { Switch } from "../../ui/Switch";
import { complain } from "../../ui/Toast";
import { touch } from "../../ui/touch";
import { levels } from "./Assistants";

export function Accounts() {
  return (
    <View>
      <If when={following()?.trouble}>
        {(problem) => (
          <View class="gap-3 pb-5">
            <Trouble of={problem()} />
            <If when={problem().kind === "signedOut"}>
              <Again />
            </If>
          </View>
        )}
      </If>
      <If when={accounts().length}>
        <Yourself />
      </If>
      <Each of={accounts()} key={(account) => account.id}>
        {(account) => (
          <Place of={account().id}>
            <Mailbox account={account()} />
          </Place>
        )}
      </Each>
      <View class="items-start gap-5 border-t border-border pt-5 first:border-t-0">
        <If when={several()}>
          <Text class="text-sm text-faint">{t(touch ? "account.order.note.touch" : "account.order.note")}</Text>
        </If>
        <Button
          kind={accounts().length ? "plain" : "primary"}
          icon="plus"
          label={t("account.add…")}
          onPress={() => signIn()}
        />
      </View>
    </View>
  );
}

/** The picture on the user's own stamp. */
const Yourself = () => (
  <Setting
    label={t("account.picture")}
    note={t("account.picture.note")}
    lead={<Stamp of={OWN} class="mr-1 w-11 rotate-2" />}
  >
    <If when={onStamp(OWN)}>
      <IconButton icon="x" label={t("who.picture.none")} onPress={() => void removePicture(OWN)} />
    </If>
    <Button label={t("who.picture…")} onPress={() => void choosePicture(OWN)} />
  </Setting>
);

const several = () => accounts().length > 1;

/** Where a mailbox stands among the others. */
const placeOf = (id: string) => accounts().findIndex((account) => account.id === id);

/** Puts a mailbox there, and the one in that place makes room for it. */
function move(id: string, place: number) {
  const others = accounts().flatMap((account) => (account.id === id ? [] : account.id));
  glide();
  attempt(() => engine.arrangeAccounts(others.toSpliced(place, 0, id)));
}

/** The place of a mailbox. Another one that is dragged over it may have it, and a line shows where that will stand. */
function Place(props: { of: string; children: JSX.Element }) {
  const line = signal<"above" | "below" | null>(null);
  return (
    <View
      canDrop={(id) => id !== props.of}
      onDragEnter={({ value }) => line.set(placeOf(value as string) < placeOf(props.of) ? "below" : "above")}
      onDragLeave={() => line.set(null)}
      onDrop={({ value }) => {
        line.set(null);
        move(value as string, placeOf(props.of));
      }}
      class="border-t border-border first:border-t-0"
    >
      {props.children}
      <If when={line()}>
        <View
          class={`pointer-events-none absolute inset-x-0 h-0.5 rounded-full bg-primary ${line() === "above" ? "-top-[1.5px]" : "-bottom-[1.5px]"}`}
        />
      </If>
    </View>
  );
}

/** Changes places with the one over it or under it, for whoever does not drag it there. */
function Move(props: { of: Account; by: -1 | 1 }) {
  const to = () => placeOf(props.of.id) + props.by;
  return (
    <IconButton
      icon={props.by < 0 ? "arrow-up" : "arrow-down"}
      label={t(props.by < 0 ? "account.up" : "account.down")}
      of={props.of.label}
      disabled={!accounts()[to()]}
      onPress={() => move(props.of.id, to())}
    />
  );
}

const Dot = (props: { of: Account }) => <View class={`size-2.5 rounded-full bg-account-${props.of.color + 1}`} />;

/** A mailbox on its way to another place. */
const Moved = (props: { account: Account }) => (
  <View class="flex-row items-center gap-2.5 rounded-full bg-popover-solid px-4 py-2 shadow-2xl ring-1 ring-border">
    <Dot of={props.account} />
    <Text class="text-base font-medium text-foreground">{props.account.label}</Text>
  </View>
);

/** Whether it takes the user to get it going again. A server that cannot be heard does not say so. */
const refused = ({ error }: Account) => !cutOff() && error !== null && curable(error);

/** Whether a letter of it does not leave because of its server for outgoing mail. All that comes in still may. */
const stays = ({ id }: Account) =>
  drafts().some(
    ({ accountId, state, error }) =>
      accountId === id && state !== "unsure" && error && (curable(error) || offline(error)),
  );

/** One mailbox: whose it is and how it is. What can be changed about it unfolds under that. */
function Mailbox(props: { account: Account }) {
  const account = () => props.account;
  const open = signal(accounts().length === 1);
  const about = () => {
    const { server, syncedAt, reaches } = account();
    if (!server) return t("account.local");
    if (syncedAt === null) return t("account.first");
    return reaches === null ? t("account.fine") : t("account.reaches", { day: fullDay(reaches) });
  };
  return (
    <Collapsible open={open()} reveal content={<Details of={account()} />}>
      <View
        role="button"
        accessibilityState={{ expanded: open() }}
        onPress={() => open.update((on) => !on)}
        onLongPress={touch && several() ? () => void Haptics.impact() : undefined}
        dragValue={several() ? account().id : undefined}
        dragPreview={<Moved account={account()} />}
        class={`group -mx-3 my-1.5 flex-row items-center gap-3.5 rounded-[10px] px-3 py-2.5 transition-colors duration-120 hover:bg-hover active:bg-press data-dragging:opacity-40 ${focus}`}
      >
        <View class="min-w-0 flex-1 flex-row gap-3.5">
          <Lead class="text-base">
            <Dot of={account()} />
          </Lead>
          <View class="min-w-0 flex-1 gap-0.5">
            <View class="flex-row flex-wrap items-baseline gap-x-2.5">
              <Text class="max-w-full text-base font-medium text-foreground">{account().label}</Text>
              <If when={account().label !== account().email}>
                <Text class="max-w-full text-base text-muted-foreground group-active:text-foreground">
                  {account().email}
                </Text>
              </If>
            </View>
            {/* A server that cannot be asked does not say how they are. */}
            <If when={!cutOff()}>
              <If
                when={account().error}
                else={
                  <Text class="text-sm text-faint group-hover:text-muted-foreground group-active:text-foreground">
                    {about()}
                  </Text>
                }
              >
                {(problem) => <Trouble of={problem()} />}
              </If>
            </If>
          </View>
        </View>
        <Icon
          name="chevron-down"
          class={`transition-transform duration-180 motion-reduce:transition-none ${open() ? "rotate-180" : ""}`}
        />
      </View>
      <If when={refused(account())}>
        <View class="pb-4 pl-6">
          <Again account={account()} />
        </View>
      </If>
    </Collapsible>
  );
}

/** What is wrong. It stands out, but is not red: here that is for what takes something away. */
const Trouble = (props: { of: Problem }) => (
  <View class="flex-row gap-1.5">
    <Lead class="text-sm">
      <Icon name={offline(props.of) ? "cloud-off" : "circle-alert"} class="tint-foreground" />
    </Lead>
    <Text class="min-w-0 flex-1 text-sm text-foreground">{trouble(props.of)}</Text>
  </View>
);

/** What ends such trouble: signing in again, to one mailbox or to the server that has all of them. */
const Again = (props: { account?: Account }) => (
  <Button
    kind="primary"
    label={t("signin.again…")}
    of={props.account?.label}
    onPress={() => signIn(props.account)}
    class="self-start"
  />
);

function Details(props: { of: Account }) {
  const account = () => props.of;
  /** The server that has all of them, if there is a choice of which one signs the user in there. */
  const door = () => (several() ? following() : null);
  const alone = () => account().signsIn && !accounts().some((one) => one.signsIn && one.id !== account().id);
  const edit = (what: Partial<Account>) => attempt(() => engine.updateAccount(account().id, what));
  return (
    <View class="pb-5 pl-6">
      <Setting wide label={t("account.label")} note={t("account.label.note")}>
        {/* Without a name it goes by its address. */}
        <Field
          label={t("account.label")}
          value={account().label === account().email ? "" : account().label}
          placeholder={account().email}
          onChange={(label) => edit({ label: label.trim() ? label : account().email })}
          class="w-60 grow"
        />
      </Setting>
      {/* Microsoft puts the name that it knows on what is sent, whatever it says here. */}
      <If when={!isMicrosoft(account())}>
        <Setting wide label={t("account.name")} note={t("account.name.note")}>
          <Field
            label={t("account.name")}
            takes="name"
            value={account().name}
            onChange={(name) => edit({ name })}
            class="w-60 grow"
          />
        </Setting>
      </If>
      <Aliases of={account()} onChange={(aliases) => edit({ aliases })} />
      <If when={several()}>
        <Setting label={t("account.order")}>
          <View class="-mr-2.5 flex-row">
            <Move of={account()} by={-1} />
            <Move of={account()} by={1} />
          </View>
        </Setting>
        <Setting label={t("account.color")} note={t("account.color.note")}>
          <Colors value={account().color} onChange={(color) => edit({ color })} />
        </Setting>
      </If>
      <Setting label={t("account.notify")} note={t(touch ? "account.notify.note.touch" : "account.notify.note")}>
        <Select
          label={t("account.notify")}
          value={account().notify}
          options={(["everything", "people", "known", "priority", "nothing"] as const).map((value) => ({
            value,
            title: t(`notify.${value}`),
            note: t(`notify.${value}.note`),
          }))}
          onChange={(notify) => edit({ notify })}
        />
      </Setting>
      <If when={reach() && (settings().agents || agents().length)}>
        <Setting label={t("account.agents")} note={t("account.agents.note")}>
          <Select
            label={t("account.agents")}
            value={account().agentLevel}
            // Sending is as far as anything goes, so allowing it limits nothing.
            options={[{ value: "send", title: t("account.agents.none") }, ...levels().slice(0, -1).reverse()]}
            onChange={(agentLevel) => edit({ agentLevel })}
          />
        </Setting>
      </If>
      <If when={door()}>
        {(to) => (
          <Setting
            label={t("account.signsIn")}
            note={t(alone() ? "account.signsIn.alone" : "account.signsIn.note", { host: hostOf(to().server) })}
          >
            <Switch
              label={t("account.signsIn")}
              checked={account().signsIn}
              disabled={alone()}
              onChange={(signsIn) => edit({ signsIn })}
            />
          </Setting>
        )}
      </If>
      <View class="flex-row flex-wrap gap-2 border-t border-border pt-4">
        {/* Where another password may help. As long as all is well nobody has to. */}
        <If when={!cutOff() && (account().error || stays(account())) && !refused(account())}>
          <Button label={t("signin.again…")} of={account().label} onPress={() => signIn(account())} />
        </If>
        <Button
          kind="danger"
          label={t("account.remove…")}
          of={account().label}
          disabled={Boolean(door()) && alone()}
          onPress={() => void askToRemove(account())}
        />
      </View>
    </View>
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
    <Setting wide label={t("account.aliases")} note={t("account.aliases.note")}>
      <Field
        multiline
        label={t("account.aliases")}
        takes="address"
        value={typed() ?? props.of.aliases.join("\n")}
        placeholder={t("account.aliases.each")}
        onChange={change}
        onBlur={leave}
        class="w-60 grow"
      />
    </Setting>
  );
}

const colors = [0, 1, 2, 3, 4, 5];

function Colors(props: { value: number; onChange: (color: number) => void }) {
  return (
    <RadioGroup axis="horizontal" accessibilityLabel={t("account.color")} class="-mr-1.5 flex-row">
      <Each of={colors}>
        {(color) => (
          <Radio
            accessibilityLabel={`${t("account.color")} ${color() + 1}`}
            checked={props.value === color()}
            onChange={() => props.onChange(color())}
            class={`group ${touch ? "size-11" : "size-8"} items-center justify-center rounded-full ${focus}`}
          >
            <View
              class={`${touch ? "size-7 group-checked:size-8" : "size-5 group-checked:size-6"} items-center justify-center rounded-full bg-account-${color() + 1}`}
            >
              <Icon name="check" class="hidden size-3.5 tint-paper group-checked:flex" />
            </View>
          </Radio>
        )}
      </Each>
    </RadioGroup>
  );
}

async function askToRemove({ id, email }: Account) {
  const server = following()?.server;
  const note = server ? t("account.remove.note.server", { host: hostOf(server) }) : t("account.remove.note");
  if (await confirm(t("account.remove.title", { email }), note, t("account.remove"))) void removeAccount(id);
}
