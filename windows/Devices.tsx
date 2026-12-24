import { Text, View } from "nsh";
import { Menu } from "nsh/desktop";
import { t } from "nsh/i18n";
import { copyLink, letIn, moveOut, pairing, unlink } from "../src/devices";
import { cutOff, following } from "../src/mail";
import type { Following, Token } from "../src/native";
import { clock, hostOf, lastUsed, trouble } from "../src/text";
import { Button, IconButton } from "../ui/Button";
import { Group, Setting } from "../ui/Form";
import { Icon } from "../ui/Icon";

/** Where the mail is kept: on this computer alone, or on a server that other devices can be linked to. */
export function Devices() {
  return (
    <If
      when={following()}
      else={
        <Group note={t("devices.alone.how")}>
          <Setting label={t("devices.alone")} note={t("devices.alone.note")} lead={<Icon name="laptop" />} />
        </Group>
      }
    >
      {(server) => <Linked to={server()} />}
    </If>
  );
}

function Linked(props: { to: Following }) {
  const tokens = letIn();
  const { shown, show } = pairing(tokens);
  return (
    <>
      <Group>
        <Setting
          label={hostOf(props.to.server)}
          note={props.to.trouble ? trouble(props.to.trouble) : t("devices.connected")}
          lead={<Icon name={cutOff() ? "cloud-off" : "server"} />}
        >
          <Button label={t("devices.unlink…")} onPress={() => void unlink(props.to)} />
        </Setting>
      </Group>
      <If when={!cutOff()}>
        <Group title={t("devices.linked")}>
          <Each of={tokens.devices()} key={(token) => token.id}>
            {(token) => <Device token={token()} onRemove={() => void tokens.remove(token())} />}
          </Each>
        </Group>
        <If
          when={shown()}
          else={
            <View class="-mt-2 flex-row">
              <Button icon="plus" label={t("devices.another…")} onPress={() => void show()} />
            </View>
          }
        >
          {(code) => (
            <Group title={t("devices.another")} note={t("devices.code.note", { time: clock(code().until) })}>
              <View class="gap-3 py-3.5">
                <Text class="text-sm text-muted-foreground">{t("devices.another.how")}</Text>
                <View class="flex-row items-center gap-3">
                  <Text class="flex-1 select-text font-mono text-xl tracking-wide text-foreground">
                    {code().code.toUpperCase()}
                  </Text>
                  <Button
                    icon="copy"
                    label={t("devices.copyLink")}
                    onPress={() => copyLink(props.to.server, code().code.toUpperCase())}
                  />
                </View>
              </View>
            </Group>
          )}
        </If>
        <Group>
          <Setting label={t("devices.moveOut")} note={t("devices.moveOut.note")}>
            <Button kind="danger" label={t("devices.moveOut…")} onPress={() => void moveOut(props.to)} />
          </Setting>
        </Group>
      </If>
    </>
  );
}

function Device(props: { token: Token; onRemove: () => void }) {
  const { name, used, this: own } = props.token;
  return (
    <Setting
      label={name}
      note={own ? t("devices.this") : lastUsed(used)}
      lead={<Icon name="monitor-smartphone" />}
    >
      <If when={!own}>
        <IconButton
          icon="ellipsis"
          label={t("act.more")}
          onPress={() => void Menu.popup([{ label: t("devices.remove…"), onSelect: props.onRemove }])}
        />
      </If>
    </Setting>
  );
}
