import { Text, View } from "nsh";
import { t } from "nsh/i18n";
import { look, newer, percent, renews, restart, showRelease, step, version } from "../../src/updates";
import { Button } from "../../ui/Button";

/** Which version this is, and what there is to do about a newer one. */
export function Version() {
  const said = () => {
    const now = step();
    if ("version" in now) return t(`update.${now.is}`, { version: now.version });
    if (now.is === "unreachable") return t("update.unreachable");
    return t(now.is === "latest" ? "update.latest" : "update.version", { version: version! });
  };
  /** How far it is, in the place of what it does. */
  const busy = () => (step().is === "looking" ? t("update.looking") : step().is === "coming" ? `${percent()}%` : null);
  return (
    <View class="items-start gap-1.5 px-4">
      <Text role="status" class={`text-sm ${newer() ? "text-foreground" : "text-muted-foreground"}`}>
        {said()}
      </Text>
      <If
        when={newer()}
        else={
          renews && (
            <Button
              small
              kind="quiet"
              label={busy() ?? t("update.check")}
              disabled={busy() !== null}
              onPress={() => void look(true)}
              class="-ml-3"
            />
          )
        }
      >
        {(one) => (
          <If
            when={one().is === "ready"}
            else={<Button small kind="primary" label={t("update.get")} onPress={() => showRelease(one().version)} />}
          >
            <Button small kind="primary" label={t("update.restart")} onPress={restart} />
            <Button
              small
              kind="quiet"
              label={t("update.news")}
              onPress={() => showRelease(one().version)}
              class="-ml-3"
            />
          </If>
        )}
      </If>
    </View>
  );
}
