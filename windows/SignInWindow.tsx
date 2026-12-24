import { effect, Scroll, Text, View, type ViewRef } from "nsh";
import { Window } from "nsh/desktop";
import { t } from "nsh/i18n";
import type { Account, Endpoint, Server } from "../src/native";
import { openLink } from "../src/reader";
import { type SignInForm, signInForm } from "../src/signin";
import { signingIn } from "../src/windows";
import { Button } from "../ui/Button";
import { Field, Labeled } from "../ui/Form";
import { Icon } from "../ui/Icon";
import { Select } from "../ui/Select";

/** Takes a mailbox in: an address, a password, and as little else as the service allows. */
export function SignInWindow() {
  return (
    <Each of={signingIn() ? [signingIn()!] : []}>
      {(open) => (
        <Window
          id="sign in"
          title={t(open().account ? "signin.again" : "signin.title")}
          titleBar={{ style: "hidden", height: 44 }}
          defaultSize={{ width: 460, height: 560 }}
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
  const { provider, working } = form;
  return (
    <View class="flex-1 bg-background">
      <View class="h-11 shrink-0" desktop={{ windowDrag: true }} />
      <Scroll class="flex-1" contentClass="gap-5 px-9 pt-1 pb-1" fadingEdgeLength={{ start: 10, end: 16 }}>
        <Text class="font-letter text-2xl font-semibold text-foreground">
          {t(form.account ? "signin.again" : "signin.title")}
        </Text>
        <Labeled label={t("signin.email")} note={provider()?.name}>
          <Field
            large
            autoFocus={!form.account}
            disabled={form.account !== null || working()}
            label={t("signin.email")}
            placeholder="hua@example.com"
            value={form.email()}
            onChange={form.email.set}
            onBlur={() => void form.look()}
            onSubmit={form.submit}
          />
        </Labeled>
        <If when={provider() && !provider()!.server} else={<Password form={form} disabled={working()} />}>
          <Text class="text-sm text-muted-foreground">{t("signin.unsupported")}</Text>
        </If>
      </Scroll>
      <View class="shrink-0 gap-3 border-t border-border px-9 py-4">
        <If when={form.error()}>
          <View class="flex-row gap-2" role="alert">
            <Icon name="circle-alert" class="mt-px tint-destructive" />
            <Text class="flex-1 select-text text-sm text-destructive">{form.error()}</Text>
          </View>
        </If>
        <View class="flex-row items-center gap-2">
          <Text class="flex-1 text-xs text-faint">{form.doing() ? t(`signin.${form.doing()!}`) : ""}</Text>
          <Button label={t("cancel")} onPress={() => signingIn.set(null)} />
          <Button
            kind="primary"
            label={t(form.account ? "signin.go" : "signin.add")}
            disabled={!form.ready()}
            busy={working()}
            onPress={() => void form.submit()}
          />
        </View>
      </View>
    </View>
  );
}

function Password(props: { form: SignInForm; disabled: boolean }) {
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
          disabled={props.disabled}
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
            disabled={props.disabled}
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
