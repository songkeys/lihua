import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { t } from "nsh/i18n";
import { accounts, fetching, mailbox } from "../src/mail";
import { type Account, engine, type Problem } from "../src/native";
import { offline, trouble } from "../src/text";
import { signingIn } from "../src/windows";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";

/** What the user should know about the mailbox itself: it is a sample, it is filling, or a server said no. */
export function Status() {
  // What the user has to see to comes before a connection that is only gone.
  const troubled = () => accounts().filter((account) => account.error);
  const refused = () => troubled().find((account) => !offline(account.error!)) ?? troubled()[0];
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
          {(account) => <Trouble account={account()} />}
        </If>
      }
    >
      <Card>
        <Text class="text-xs text-muted-foreground">{t("status.sample")}</Text>
        <Button small label={t("account.add…")} onPress={() => signingIn.set({ account: null })} class={onGlass} />
      </Card>
    </If>
  );
}

/** The kinds of trouble that signing in again can end. */
const signIn: Problem["kind"][] = ["password", "noPassword", "noPasswords", "certificate", "insecure"];

function Trouble(props: { account: Account }) {
  const problem = () => props.account.error!;
  return (
    <Card>
      <View class="flex-row items-center gap-1.5">
        <Icon
          name={offline(problem()) ? "cloud-off" : "circle-alert"}
          class={`size-3.5 ${offline(problem()) ? "tint-faint" : "tint-destructive"}`}
        />
        <Text class="flex-1 truncate text-xs font-medium text-foreground">{props.account.label}</Text>
      </View>
      <Text class="line-clamp-6 text-xs text-muted-foreground">{trouble(problem())}</Text>
      <If
        when={signIn.includes(problem().kind)}
        else={<Button small label={t("status.again")} onPress={() => engine.refresh()} class={onGlass} />}
      >
        <Button
          small
          label={t("signin.again…")}
          onPress={() => signingIn.set({ account: props.account })}
          class={onGlass}
        />
      </If>
    </Card>
  );
}

/** In the dark a button stands out from the glass by being lighter, not darker. */
const onGlass = "self-start dark:bg-glass-selected dark:hover:bg-selected";

const Card = (props: { children: JSX.Element }) => (
  <View class="mb-2 gap-2 rounded-[10px] border border-border bg-glass-hover px-3 py-2.5">{props.children}</View>
);
