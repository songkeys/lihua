import { effect, type JSX, Scroll, Text, View, type ViewRef } from "nsh";
import { OtpInput, type OtpInputRef, Radio, RadioGroup } from "nsh/base";
import { Window } from "nsh/desktop";
import { t } from "nsh/i18n";
import type { Account, Endpoint, Lihua, Server } from "../src/native";
import { openLink } from "../src/reader";
import { official, type Place, type SignInForm, signInForm } from "../src/signin";
import { hostOf } from "../src/text";
import { signingIn } from "../src/windows";
import { Button } from "../ui/Button";
import { Field, Labeled } from "../ui/Form";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { Select } from "../ui/Select";

/**
 * Takes a mailbox in: an address, a password, and as little else as the
 * service allows. Before the first one it asks where the mail is to be kept.
 */
export function SignInWindow() {
  return (
    <Each of={signingIn() ? [signingIn()!] : []}>
      {(open) => (
        <Window
          id="sign in"
          title={t(open().account ? "signin.again" : "signin.title")}
          titleBar={{ style: "hidden", height: 44 }}
          defaultSize={{ width: 460, height: 620 }}
          minSize={{ width: 420, height: 460 }}
          onOpenChange={(e) => !e.open && signingIn.set(null)}
        >
          <Form account={open().account} />
        </Window>
      )}
    </Each>
  );
}

function Form(props: { account: Account | null }) {
  const form = signInForm(props.account);
  return (
    <View class="flex-1 bg-background">
      <View class="h-11 shrink-0" desktop={{ windowDrag: true }} />
      {(() => {
        switch (form.page()) {
          case "place":
            return <WherePage form={form} />;
          case "account":
            return <AccountPage form={form} />;
          case "code":
            return <CodePage form={form} />;
        }
      })()}
    </View>
  );
}

/** What one page asks; under it, what came of the answer and the ways back and on. */
function Page(props: {
  form: SignInForm;
  title: string;
  go: string;
  ready: boolean;
  onGo: () => Promise<void>;
  children: JSX.Element;
}) {
  const { error, doing, working, before, show } = props.form;
  return (
    <>
      <Scroll class="flex-1" contentClass="gap-5 px-9 pt-1 pb-1" fadingEdgeLength={{ start: 10, end: 16 }}>
        <Text class="font-letter text-2xl font-semibold text-foreground">{props.title}</Text>
        {props.children}
      </Scroll>
      <View class="shrink-0 gap-3 border-t border-border px-9 py-4">
        <If when={error()}>
          <View class="flex-row gap-2" role="alert">
            <Icon name="circle-alert" class="mt-px tint-destructive" />
            <Text class="flex-1 select-text text-sm text-destructive">{error()}</Text>
          </View>
        </If>
        <View class="flex-row items-center gap-2">
          <Text class="flex-1 text-xs text-faint">{doing() ? t(`signin.${doing()!}`) : ""}</Text>
          <If when={before()} else={<Button label={t("cancel")} onPress={() => signingIn.set(null)} />}>
            <Button label={t("back")} disabled={working()} onPress={() => show(before()!)} />
          </If>
          <Button
            kind="primary"
            label={props.go}
            disabled={!props.ready}
            busy={working()}
            onPress={() => void props.onGo()}
          />
        </View>
      </View>
    </>
  );
}

/** Asks where the mail is to be kept, as an RSS reader does: on a server, or on this computer alone. */
function WherePage(props: { form: SignInForm }) {
  const { place, typed, working, goOn } = props.form;
  return (
    <Page
      form={props.form}
      title={t("signin.place")}
      go={t("signin.continue")}
      ready={place() !== "own" || typed().trim() !== ""}
      onGo={goOn}
    >
      <RadioGroup axis="vertical" accessibilityLabel={t("signin.place")} class="gap-2.5">
        <Choice form={props.form} place="official" icon="cloud" />
        <Choice form={props.form} place="own" icon="server" />
        <If when={place() === "own"}>
          <View class="pt-1 pb-3">
            <Labeled label={t("signin.address")}>
              <Field
                large
                autoFocus
                readonly={working()}
                label={t("signin.address")}
                placeholder="lihua.example.com"
                value={typed()}
                onChange={typed.set}
                onSubmit={goOn}
              />
              <Text class="mt-2 text-xs text-muted-foreground">{t("signin.address.note")}</Text>
            </Labeled>
          </View>
        </If>
        <Choice form={props.form} place="here" icon="laptop" />
      </RadioGroup>
    </Page>
  );
}

/** One place for the mail, and what comes with it. */
function Choice(props: { form: SignInForm; place: Place; icon: IconName }) {
  const { place, working } = props.form;
  const soon = props.place === "official" && !official;
  return (
    <Radio
      checked={place() === props.place}
      disabled={soon || working()}
      onChange={() => place.set(props.place)}
      class={`group flex-row gap-3 rounded-[12px] border border-border bg-list px-4 py-3.5 transition-colors duration-120 hover:bg-hover checked:border-primary checked:bg-primary/5 focus-visible:ring-2 focus-visible:ring-ring ${soon ? "opacity-60" : ""}`}
    >
      <Icon name={props.icon} class="mt-px size-[18px] group-checked:tint-primary" />
      <View class="min-w-0 flex-1 gap-1">
        <View class="flex-row items-center gap-2">
          <Text class="text-[14px] font-medium text-foreground">{t(`place.${props.place}`)}</Text>
          <If when={props.place === "official"}>
            <Text class="rounded-[5px] bg-primary/10 px-1.5 py-px text-xs text-primary">
              {t(soon ? "place.soon" : "place.recommended")}
            </Text>
          </If>
        </View>
        <Text class="text-sm text-muted-foreground">{t(`place.${props.place}.note`)}</Text>
      </View>
    </Radio>
  );
}

/** Asks for the code that another device shows. */
function CodePage(props: { form: SignInForm }) {
  const { code, keeper, link } = props.form;
  let field!: OtpInputRef;
  // Its native field is there with the first frame; before that it takes no focus.
  effect(() => void requestAnimationFrame(() => field.focus()));
  return (
    <Page form={props.form} title={t("signin.code")} go={t("signin.link")} ready={code().length === 10} onGo={link}>
      <Text class="text-sm text-muted-foreground">{t("signin.code.note", { host: hostOf(keeper()!.server) })}</Text>
      <OtpInput
        ref={field}
        length={10}
        groups={2}
        validationType="alphanumeric"
        accessibilityLabel={t("signin.code.label")}
        value={code()}
        onChange={(e) => code.set(e.value)}
        onComplete={() => void link()}
        class="flex-row justify-center gap-4 pt-2"
        groupClass="flex-row gap-1"
        cellClass="h-10 w-8 items-center justify-center rounded-[8px] border border-input bg-card font-mono text-lg text-foreground focus:ring-2 focus:ring-ring"
        caretClass="h-5 w-px bg-foreground"
      />
    </Page>
  );
}

function AccountPage(props: { form: SignInForm }) {
  const { form } = props;
  const { provider, working, keeper, invitation } = form;
  const invited = () => keeper()?.open === false;
  return (
    <Page
      form={form}
      title={t(form.account ? "signin.again" : "signin.title")}
      go={t(form.account ? "signin.go" : "signin.add")}
      ready={form.ready()}
      onGo={form.submit}
    >
      <If when={keeper()}>{(server) => <Keeper of={server()} onCode={() => form.show("code")} />}</If>
      <If when={invited()}>
        <Labeled label={t("signin.invitation")} note={t("signin.invitation.note")}>
          <Field
            large
            autoFocus={form.first}
            readonly={working()}
            label={t("signin.invitation")}
            value={invitation()}
            onChange={invitation.set}
            onSubmit={form.submit}
          />
        </Labeled>
      </If>
      <Labeled label={t("signin.email")} note={provider()?.name}>
        <Field
          large
          autoFocus={!form.account && !(form.first && invited())}
          disabled={form.account !== null}
          readonly={working()}
          label={t("signin.email")}
          placeholder="hua@example.com"
          value={form.email()}
          onChange={form.email.set}
          onBlur={() => void form.look()}
          onSubmit={form.submit}
        />
      </Labeled>
      <If when={provider() && !provider()!.server} else={<Password form={form} />}>
        <Text class="text-sm text-muted-foreground">{t("signin.unsupported")}</Text>
      </If>
    </Page>
  );
}

/** The server that the mailbox goes to, and how to come to it without one. */
const Keeper = (props: { of: Lihua; onCode: () => void }) => (
  <View class="gap-1.5 rounded-[12px] border border-border bg-list px-4 py-3">
    <View class="flex-row items-center gap-2">
      <Icon name="server" />
      <Text class="flex-1 truncate text-sm font-medium text-foreground">{hostOf(props.of.server)}</Text>
      <Button small label={t("signin.useCode…")} onPress={props.onCode} />
    </View>
    <Text class="text-xs text-muted-foreground">{t("signin.before")}</Text>
  </View>
);

function Password(props: { form: SignInForm }) {
  const { form } = props;
  const page = () => form.provider()?.passwordPage;
  const known = () => form.provider() !== null || form.server() !== null;
  return (
    <>
      <Labeled label={t(page() ? "signin.appPassword" : "signin.password")}>
        <Field
          large
          masked
          autoFocus={form.account !== null}
          readonly={form.working()}
          label={t(page() ? "signin.appPassword" : "signin.password")}
          value={form.password()}
          onChange={form.password.set}
          onSubmit={form.submit}
        />
        <If when={page()}>
          <View class="mt-2 flex-row items-start gap-3">
            <Text class="flex-1 text-xs text-muted-foreground">{t("signin.appPassword.note")}</Text>
            <Button small icon="external-link" label={t("signin.appPassword.make")} onPress={() => openLink(page()!)} />
          </View>
        </If>
        <If when={form.provider()?.advice}>
          <Text class="mt-2 text-xs text-muted-foreground">{t(`signin.advice.${form.provider()!.advice!}`)}</Text>
        </If>
      </Labeled>
      <If when={!form.account}>
        <Labeled label={t("signin.name")}>
          <Field
            large
            readonly={form.working()}
            label={t("signin.name")}
            placeholder={t("letter.signature")}
            value={form.name()}
            onChange={form.name.set}
            onSubmit={form.submit}
          />
        </Labeled>
      </If>
      <If when={known()}>
        <View class="gap-3">
          <View
            role="button"
            accessibilityLabel={t("signin.server")}
            accessibilityState={{ expanded: form.serverOpen() }}
            onPress={() => form.serverOpen.update((open) => !open)}
            class="-ml-1 flex-row items-center gap-1 self-start rounded-[6px] py-0.5 pr-2 pl-0.5 hover:bg-hover"
          >
            <Icon name={form.serverOpen() ? "chevron-down" : "chevron-right"} class="size-3.5 tint-faint" />
            <Text class="text-sm text-muted-foreground">{t("signin.server")}</Text>
          </View>
          <If when={form.serverOpen() && form.server()}>
            <ServerFields server={form.server()!} onChange={form.chosen.set} onSubmit={form.submit} />
          </If>
        </View>
      </If>
    </>
  );
}

function ServerFields(props: { server: Server; onChange: (server: Server) => void; onSubmit: () => void }) {
  const change = (what: Partial<Server>) => props.onChange({ ...props.server, ...what });
  const missing = !props.server.imap.host;
  let fields!: ViewRef;
  // They open at the foot of the window, below what is in view.
  effect(() => fields.reveal({ vertical: "nearest" }));
  return (
    <View ref={fields} class="gap-3 pb-5">
      <EndpointFields
        label={t("signin.imap")}
        at={props.server.imap}
        autoFocus={missing}
        onChange={(imap) => change({ imap })}
        onSubmit={props.onSubmit}
      />
      <EndpointFields
        label={t("signin.smtp")}
        at={props.server.smtp}
        onChange={(smtp) => change({ smtp })}
        onSubmit={props.onSubmit}
      />
      <Labeled label={t("signin.username")}>
        <Field
          label={t("signin.username")}
          value={props.server.username}
          onChange={(username) => change({ username })}
          onSubmit={props.onSubmit}
        />
      </Labeled>
    </View>
  );
}

function EndpointFields(props: {
  label: string;
  at: Endpoint;
  autoFocus?: boolean;
  onChange: (at: Endpoint) => void;
  onSubmit: () => void;
}) {
  const change = (what: Partial<Endpoint>) => props.onChange({ ...props.at, ...what });
  return (
    <Labeled label={props.label}>
      <View class="flex-row items-center gap-2">
        <Field
          class="min-w-0 flex-1"
          autoFocus={props.autoFocus}
          label={t("signin.host")}
          placeholder="mail.example.com"
          value={props.at.host}
          onChange={(host) => change({ host: host.trim() })}
          onSubmit={props.onSubmit}
        />
        <Field
          class="w-[68px]"
          label={t("signin.port")}
          value={String(props.at.port || "")}
          onChange={(port) => change({ port: Math.min(Number(port.replace(/\D/g, "").slice(0, 5)), 65535) })}
          onSubmit={props.onSubmit}
        />
        <Select
          label={t("signin.security")}
          value={props.at.security}
          onChange={(security) => change({ security })}
          options={[
            { value: "tls", title: "TLS" },
            { value: "starttls", title: "STARTTLS" },
            { value: "plain", title: t("signin.plain") },
          ]}
        />
      </View>
    </Labeled>
  );
}
