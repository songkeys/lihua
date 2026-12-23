import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { t } from "nsh/i18n";
import { accounts, fetching, mailbox } from "../src/mail";
import { signingIn } from "../src/windows";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";

/** What the user should know about the mailbox itself: it is a sample, it is filling, or a server said no. */
export function Status() {
  const refused = () => accounts().find((account) => account.error);
  const share = () => {
    const all = Object.values(fetching());
    const total = all.reduce((sum, one) => sum + one.total, 0);
    return total ? all.reduce((sum, one) => sum + one.done, 0) / total : null;
  };
  return (
    <If
      when={mailbox() === "sample"}
      else={
        <If
          when={refused()}
          else={
            <If when={share() !== null}>
              <Card>
                <Text class="text-xs text-muted-foreground">{t("status.fetching")}</Text>
                <View class="h-[3px] overflow-hidden rounded-full bg-glass-selected">
                  <View
                    class="h-full rounded-full bg-primary transition-all duration-240"
                    style={{ width: `${Math.round(share()! * 100)}%` }}
                  />
                </View>
              </Card>
            </If>
          }
        >
          {(account) => (
            <Card>
              <View class="flex-row items-center gap-1.5">
                <Icon name="circle-alert" class="size-3.5 tint-destructive" />
                <Text class="flex-1 truncate text-xs font-medium text-foreground">{account().label}</Text>
              </View>
              <Text class="line-clamp-4 text-xs text-muted-foreground">{account().error}</Text>
              <Button
                small
                label={t("signin.again…")}
                onPress={() => signingIn.set({ account: account() })}
                class="self-start"
              />
            </Card>
          )}
        </If>
      }
    >
      <Card>
        <Text class="text-xs text-muted-foreground">{t("status.sample")}</Text>
        <Button small label={t("account.add…")} onPress={() => signingIn.set({ account: null })} class="self-start" />
      </Card>
    </If>
  );
}

const Card = (props: { children: JSX.Element }) => (
  <View class="mb-2 gap-2 rounded-[10px] border border-border bg-glass-hover px-3 py-2.5">{props.children}</View>
);
