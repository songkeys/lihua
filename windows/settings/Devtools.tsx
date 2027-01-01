import { fpsEnabled, setFpsEnabled, Text } from "nsh";
import { t } from "nsh/i18n";
import { anew, assist, beginAnew, busy, kinds, preview, running, saying, sayings } from "../../src/devtools";
import { accounts } from "../../src/mail";
import { step } from "../../src/updates";
import { Button } from "../../ui/Button";
import { Group, Setting } from "../../ui/Form";
import { Select } from "../../ui/Select";
import { Switch } from "../../ui/Switch";
import { complain, toast } from "../../ui/Toast";

const updates = ["latest", "coming", "ready", "out"] as const;

/** What there is for whoever works on Lihua to try out, each by a press. */
export function Devtools() {
  const update = () => updates.find((one) => one === step().is) ?? "latest";
  return (
    <>
      <Group title={t("devtools.first")} note={t("devtools.first.note")}>
        <Setting label={t(anew() ? "devtools.first.on" : "devtools.first.off")}>
          <If when={anew()}>
            <Button small label={t("devtools.first.back")} disabled={busy()} onPress={() => void beginAnew(false)} />
          </If>
          <Button small label={t("devtools.first.start")} disabled={busy()} onPress={() => void beginAnew(true)} />
        </Setting>
        <Setting label={t("devtools.servers")} note={t("devtools.servers.note")}>
          <Select
            label={t("devtools.servers")}
            value={saying()}
            onChange={(to) => saying.set(to)}
            options={sayings.map((value) => ({ value, title: t(`devtools.servers.${value}`) }))}
          />
        </Setting>
      </Group>
      <Group title={t("devtools.notices")}>
        <Each of={kinds}>
          {(kind) => {
            const label = () => t(`devtools.${kind()}`);
            return (
              <Setting label={label()}>
                <Button small label={t("devtools.here")} of={label()} onPress={() => void preview(kind(), false)} />
                <Button small label={t("devtools.system")} of={label()} onPress={() => void preview(kind(), true)} />
              </Setting>
            );
          }}
        </Each>
        <Setting label={t("devtools.sends")}>
          <Button
            small
            label={t("devtools.sends.now")}
            of={t("devtools.sends")}
            disabled={!accounts().length}
            onPress={assist}
          />
        </Setting>
      </Group>
      <Group title={t("devtools.rest")}>
        <Setting label={t("devtools.toast")}>
          <Button
            small
            label={t("devtools.toast.undo")}
            onPress={() => toast(t("devtools.toast.text"), { label: t("undo"), run: () => {} })}
          />
          <Button small label={t("devtools.toast.bad")} onPress={() => complain(t("devtools.toast.bad.text"))} />
        </Setting>
        <Setting label={t("devtools.update")}>
          <Select
            label={t("devtools.update")}
            value={update()}
            onChange={(is) => step.set(is === "latest" ? { is } : { is, version: "9.9.9" })}
            options={updates.map((value) => ({ value, title: t(`devtools.update.${value}`) }))}
          />
        </Setting>
        <Setting label={t("devtools.frames")}>
          <Switch label={t("devtools.frames")} checked={fpsEnabled()} onChange={setFpsEnabled} />
        </Setting>
        <Setting label={t("devtools.running")}>
          <Text class="text-sm text-muted-foreground">{running}</Text>
        </Setting>
      </Group>
    </>
  );
}
