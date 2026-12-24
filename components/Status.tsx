import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { Progress } from "nsh/base";
import { t } from "nsh/i18n";
import { accounts, cutOff, fetching, following, mailbox } from "../src/mail";
import { type Account, engine, type Following, type Problem } from "../src/native";
import { explain, hostOf, moment, offline, trouble } from "../src/text";
import { signingIn } from "../src/windows";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";

/** What the user should know about the mailbox itself, one thing at a time: the first here that is so. */
export function Status() {
  const own = () => mailbox() === "own";
  // What the user has to see to comes before a connection that is only gone.
  const troubled = () => accounts().filter((account) => account.error);
  const refused = () => troubled().find((account) => !offline(account.error!)) ?? troubled()[0];
  const well = () => own() && !cutOff() && !troubled().length;
  // A server does not say how far it is, only when it is there.
  const filling = () => (following() && !following()!.heardAt) || accounts().some(({ syncedAt }) => syncedAt === null);
  return (
    <>
      <If when={mailbox() === "sample"}>
        <Card>
          <Text class="text-xs text-muted-foreground">{t("status.sample")}</Text>
          <AddAccount />
        </Card>
      </If>
      <If when={own() && cutOff() ? following() : null}>{(server) => <CutOff from={server()} />}</If>
      <If when={own() && !cutOff() ? refused() : null}>{(account) => <Trouble account={account()} />}</If>
      <If when={well() && filling()}>
        <Fetching />
      </If>
      <If when={well() && !filling() && !accounts().length}>
        <Card>
          <Text class="text-xs text-muted-foreground">{t("status.empty")}</Text>
          <AddAccount />
        </Card>
      </If>
    </>
  );
}

const AddAccount = () => (
  <Button small label={t("account.add…")} onPress={() => signingIn.set({ account: null })} class={onGlass} />
);

function Fetching() {
  const share = () => {
    const all = Object.values(fetching());
    const total = all.reduce((sum, one) => sum + one.total, 0);
    return total ? (all.reduce((sum, one) => sum + one.done, 0) / total) * 100 : null;
  };
  return (
    <Card>
      <Text class="text-xs text-muted-foreground">{t("status.fetching")}</Text>
      <Progress
        value={share() ?? 0}
        indeterminate={share() === null}
        accessibilityLabel={t("status.fetching")}
        trackClass="h-[3px] overflow-hidden rounded-full bg-glass-selected"
        indicatorClass={`h-full rounded-full bg-primary ${share() === null ? "w-1/3 animate-pulse motion-reduce:animate-none" : "transition-all duration-240"}`}
      />
    </Card>
  );
}

/** The server that has the mail cannot be heard: what is here is how things were. */
function CutOff(props: { from: Following }) {
  const problem = () => props.from.trouble!;
  const signedOut = () => problem().kind === "signedOut";
  const said = () => {
    const { heardAt, server } = props.from;
    if (!offline(problem())) return explain(problem());
    if (!heardAt) return t("status.offline", { host: hostOf(server) });
    return t("status.cutOff", { time: moment(heardAt, true) });
  };
  return (
    <Card>
      <Heading of={problem()}>{hostOf(props.from.server)}</Heading>
      <Text class="line-clamp-6 text-xs text-muted-foreground">{said()}</Text>
      <If when={signedOut()} else={<Again />}>
        <SignIn account={null} />
      </If>
    </Card>
  );
}

/** The kinds of trouble that signing in again can end. */
const signIn: Problem["kind"][] = ["password", "noPassword", "noPasswords", "certificate", "insecure"];

function Trouble(props: { account: Account }) {
  const problem = () => props.account.error!;
  return (
    <Card>
      <Heading of={problem()}>{props.account.label}</Heading>
      <Text class="line-clamp-6 text-xs text-muted-foreground">{trouble(problem())}</Text>
      <If when={signIn.includes(problem().kind)} else={<Again />}>
        <SignIn account={props.account} />
      </If>
    </Card>
  );
}

function Heading(props: { of: Problem; children: string }) {
  return (
    <View class="flex-row items-center gap-1.5">
      <Icon
        name={offline(props.of) ? "cloud-off" : "circle-alert"}
        class={`size-3.5 ${offline(props.of) ? "tint-faint" : "tint-destructive"}`}
      />
      <Text class="flex-1 truncate text-xs font-medium text-foreground">{props.children}</Text>
    </View>
  );
}

const Again = () => <Button small label={t("status.again")} onPress={() => engine.refresh()} class={onGlass} />;

const SignIn = (props: { account: Account | null }) => (
  <Button
    small
    label={t("signin.again…")}
    onPress={() => signingIn.set({ account: props.account })}
    class={onGlass}
  />
);

/** In the dark a button stands out from the glass by being lighter, not darker. */
const onGlass = "self-start dark:bg-glass-selected dark:hover:bg-selected";

const Card = (props: { children: JSX.Element }) => (
  <View class="mb-2 gap-2 rounded-[10px] border border-border bg-glass-hover px-3 py-2.5">{props.children}</View>
);
