import { type JSX, network, Text, View } from "nsh";
import { Progress } from "nsh/base";
import { t } from "nsh/i18n";
import { failure, openDraft } from "../src/letters";
import { accounts, arriving, cutOff, failed, fetching, following, home, mailbox } from "../src/mail";
import { type Account, type Draft, engine, type Following, type Problem } from "../src/native";
import { signIn } from "../src/signin";
import { curable, explain, hostOf, moment, offline, trouble } from "../src/text";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";

/** What the user should know about the mailbox itself, one thing at a time, under the list: the first here that is so. */
export function Status() {
  const own = () => mailbox() === "own";
  // What the user has to see to comes before a connection that is only gone.
  const troubled = () => accounts().filter((account) => account.error);
  const refused = () => troubled().find((account) => !offline(account.error!)) ?? troubled()[0];
  // Without any network it is no use to name a server, or to press something.
  const unplugged = () => {
    const problem = cutOff() ? following()!.trouble : refused()?.error;
    return own() && !network().online && problem && offline(problem) ? problem : null;
  };
  // In the inbox it is seen itself.
  const back = () => (home() ? undefined : failed()[0]);
  const well = () => own() && !cutOff() && !troubled().length && !back();
  return (
    <>
      <If when={mailbox() === "sample"}>
        <Card>
          <Text class="min-w-0 flex-1 basis-[140px] text-[13px]/[18px] text-muted-foreground">
            {t("status.sample")}
          </Text>
          <AddAccount />
        </Card>
      </If>
      <If when={unplugged()}>
        {(problem) => (
          <Card>
            <Icon name="cloud-off" class="size-4" />
            <Text class="min-w-0 flex-1 text-[13px]/[18px] text-muted-foreground">{trouble(problem())}</Text>
          </Card>
        )}
      </If>
      <If when={own() && cutOff() && !unplugged() ? following() : null}>{(server) => <CutOff from={server()} />}</If>
      <If when={own() && !cutOff() && !unplugged() ? refused() : null}>
        {(account) => <Trouble account={account()} />}
      </If>
      <If when={own() && !cutOff() && !troubled().length ? back() : null}>{(draft) => <Back draft={draft()} />}</If>
      <If when={well() && arriving()}>
        <Fetching />
      </If>
      <If when={well() && !arriving() && !accounts().length}>
        <Card>
          <Text class="min-w-0 flex-1 text-[13px]/[18px] text-muted-foreground">{t("status.empty")}</Text>
          <AddAccount />
        </Card>
      </If>
    </>
  );
}

const AddAccount = () => <Button small kind="primary" label={t("account.add…")} onPress={() => signIn()} />;

function Fetching() {
  const share = () => {
    const all = Object.values(fetching());
    const total = all.reduce((sum, one) => sum + one.total, 0);
    return total ? (all.reduce((sum, one) => sum + one.done, 0) / total) * 100 : null;
  };
  return (
    <Card>
      <Text class="text-[13px]/[18px] text-muted-foreground">{t("status.fetching")}</Text>
      <Progress
        value={share() ?? 0}
        indeterminate={share() === null}
        accessibilityLabel={t("status.fetching")}
        trackClass="h-[3px] w-28 overflow-hidden rounded-full bg-press"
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
      <Text class="w-full text-[13px]/[18px] text-muted-foreground">{said()}</Text>
      <If when={signedOut()} else={<Again />}>
        <SignIn account={null} />
      </If>
    </Card>
  );
}

function Trouble(props: { account: Account }) {
  const problem = () => props.account.error!;
  return (
    <Card>
      <Heading of={problem()}>{props.account.label}</Heading>
      <Text class="w-full text-[13px]/[18px] text-muted-foreground">{trouble(problem())}</Text>
      <If when={curable(problem())} else={<Again />}>
        <SignIn account={props.account} />
      </If>
    </Card>
  );
}

/** A letter that did not get through, wherever else the user is. */
const Back = (props: { draft: Draft }) => (
  <Card>
    <View class="min-w-0 shrink flex-row items-center gap-1.5">
      <Icon name="circle-alert" class="size-4 tint-destructive" />
      <Text class="shrink truncate text-sm font-medium text-foreground">{failure(props.draft)}</Text>
    </View>
    <Button small label={t("look")} onPress={() => openDraft(props.draft)} />
  </Card>
);

function Heading(props: { of: Problem; children: string }) {
  return (
    <View class="shrink-0 flex-row items-center gap-1.5">
      <Icon
        name={offline(props.of) ? "cloud-off" : "circle-alert"}
        class={`size-4 ${offline(props.of) ? "" : "tint-destructive"}`}
      />
      <Text class="truncate text-sm font-medium text-foreground">{props.children}</Text>
    </View>
  );
}

const Again = () => <Button small label={t("status.again")} onPress={() => engine.refresh()} />;

const SignIn = (props: { account: Account | null }) => (
  <Button small kind="primary" label={t("signin.again…")} onPress={() => signIn(props.account)} />
);

const Card = (props: { children: JSX.Element }) => (
  <View class="shrink-0 pr-2 pb-2.5">
    <View class="flex-row flex-wrap items-center gap-x-3 gap-y-2 rounded-[14px] bg-glass px-3.5 py-2.5 text-pretty ring-1 ring-border">
      {props.children}
    </View>
  </View>
);
