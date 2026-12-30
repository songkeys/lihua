import { announce, effect, Text, View, type ViewRef } from "nsh";
import { t } from "nsh/i18n";
import { copyLink, letIn, moveOut, pairing, unlink } from "../../src/devices";
import { cutOff, following, mailbox } from "../../src/mail";
import type { Following, Token } from "../../src/native";
import { isOfficial, moveMail, signIn } from "../../src/signin";
import { aloud, clock, hostOf, lastUsed, offline, trouble } from "../../src/text";
import { Button } from "../../ui/Button";
import { Group, Setting } from "../../ui/Form";
import { Icon } from "../../ui/Icon";
import { DEVICE } from "../../ui/touch";

/** Where the mail is kept: on this computer alone, or on a server that other devices can be linked to. */
export function Devices() {
  return (
    // Unlinked, there is none, while the settings go down on a phone.
    <If when={following()} else={mailbox() && <Alone />}>
      {(server) => <Linked to={server()} />}
    </If>
  );
}

const Alone = () => (
  <>
    <Group>
      <Setting label={t("devices.alone")} note={t("devices.alone.note")} lead={<Icon name={DEVICE} class="size-5" />} />
    </Group>
    <Group title={t("devices.several")}>
      <View class="gap-4">
        <Text class="text-base text-muted-foreground">{t("devices.alone.how")}</Text>
        <Button label={t("devices.move…")} onPress={moveMail} class="self-start" />
      </View>
    </Group>
  </>
);

function Linked(props: { to: Following }) {
  const tokens = letIn();
  const { shown, show } = pairing(tokens);
  const wrong = () => props.to.trouble;
  return (
    <>
      <Group>
        <Setting
          label={hostOf(props.to.server)}
          note={wrong() ? trouble(wrong()!) : t("devices.connected")}
          wrong={wrong() !== null}
          lead={<Icon name={!wrong() ? "server" : offline(wrong()!) ? "cloud-off" : "circle-alert"} class="size-5" />}
        >
          <If when={wrong()?.kind === "signedOut"}>
            <Button kind="primary" label={t("signin.again…")} onPress={() => signIn()} />
          </If>
          <Button label={t("devices.unlink…")} onPress={() => void unlink(props.to)} />
        </Setting>
      </Group>
      <If when={!cutOff()}>
        <Group title={t("devices.linked")}>
          <Each of={tokens.devices()} key={(token) => token.id}>
            {(token) => <Device token={token()} onRemove={() => void tokens.remove(token())} />}
          </Each>
          <View class="border-t border-border pt-4">
            <If
              when={shown()}
              else={<Button icon="plus" label={t("devices.another…")} onPress={() => void show()} class="self-start" />}
            >
              {(code) => <Pairing code={code().code.toUpperCase()} until={code().until} server={props.to.server} />}
            </If>
          </View>
        </Group>
        <View class="border-t border-border">
          <Setting label={t("devices.moveOut")} note={t("devices.moveOut.note")}>
            <Button kind="danger" label={t("devices.moveOut…")} onPress={() => void moveOut(props.to)} />
          </Setting>
        </View>
      </If>
    </>
  );
}

/** What to do on the other device, and the code for it. */
function Pairing(props: { code: string; until: number; server: string }) {
  let place!: ViewRef;
  // There is no address of it to fill in, so the code is as good as a link.
  const official = () => isOfficial(props.server);
  // It takes more room than the button did, and what it does not have lies below what is in view.
  effect(() => {
    place.reveal({ vertical: "nearest" });
    announce(aloud(t("devices.another"), props.code));
  });
  return (
    <View ref={place} class="-mb-8 gap-3 pb-8">
      <View class="gap-0.5">
        <Text class="text-base text-foreground">{t("devices.another")}</Text>
        <Text class="text-sm text-faint">
          {t(official() ? "devices.another.official" : "devices.another.how", { host: hostOf(props.server) })}
        </Text>
      </View>
      <View class="flex-row flex-wrap items-center gap-x-4 gap-y-3 rounded-[10px] border border-border bg-well px-4 py-3.5">
        <View class="shrink grow basis-52 gap-0.5">
          <Text class="select-text font-mono text-2xl tracking-wide text-foreground">{props.code}</Text>
          <Text class="text-sm text-faint">{t("devices.code.note", { time: clock(props.until) })}</Text>
        </View>
        <If when={!official()}>
          <Button icon="copy" label={t("devices.copyLink")} onPress={() => copyLink(props.server, props.code)} />
        </If>
      </View>
    </View>
  );
}

function Device(props: { token: Token; onRemove: () => void }) {
  return (
    <Setting label={props.token.name} note={props.token.this ? t("devices.this") : lastUsed(props.token.used)}>
      <If when={!props.token.this}>
        <Button small label={t("devices.remove…")} of={props.token.name} onPress={props.onRemove} />
      </If>
    </Setting>
  );
}
