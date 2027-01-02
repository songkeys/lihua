import {
  announce,
  Clipboard,
  createAnimatedValue,
  createMotion,
  effect,
  fontScale,
  type InputRef,
  type JSX,
  lifecycle,
  openUrl,
  Scroll,
  type Signal,
  signal,
  Text,
  untracked,
  View,
  type ViewRef,
} from "nsh";
import { Input, OtpInput, type OtpInputRef, Progress, Radio, RadioGroup } from "nsh/base";
import { t } from "nsh/i18n";
import { desk, low } from "../src/desk";
import { copying } from "../src/files";
import { onDesk } from "../src/letters";
import { accounts, following } from "../src/mail";
import type { Endpoint, Hosts, Provider } from "../src/native";
import {
  AWAY,
  codeOf,
  lengthOf,
  moving,
  type Place,
  putAway,
  serviceOf,
  type SignInForm,
  signingIn,
  wholeOf,
} from "../src/signin";
import { chinese, explain, hostOf, listed, spaced } from "../src/text";
import { Button } from "../ui/Button";
import { focus } from "../ui/focus";
import { Field, Labeled } from "../ui/Form";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { Lead } from "../ui/Lead";
import { Select } from "../ui/Select";
import { DEVICE, keys, touch } from "../ui/touch";
import { Said, untilElse } from "./Answer";
import { CORNER, Crown, Kind } from "./Composer";
import { bring, slide } from "./motion";
import { lying, paper } from "./Paper";
import { Postage } from "./Stamp";

/** The answer to the letter that greets: whose mailbox it is, and what it takes to get in. */
export function SignIn(props: { form: SignInForm }) {
  const { form } = props;
  return (
    <>
      {(() => {
        switch (form.page()) {
          case "account":
            return <Mailbox form={form} />;
          case "place":
            return <Where form={form} />;
          case "code":
            return <Code form={form} />;
          case "move":
            return <Move form={form} />;
        }
      })()}
    </>
  );
}

/** The sheet for it among the mail: it comes in over the lower edge of the window and lies down, and goes back there. */
export function SigningIn(props: { form: SignInForm }) {
  const { form } = props;
  const here = () => signingIn() === form || form.stamped();
  // Once it is stamped it leaves by itself.
  const end = () => signingIn() === form && !form.stamped() && putAway();
  untilElse(end);
  effect(() => void (onDesk() && untracked(end)));
  const down = createAnimatedValue(1);
  effect(() => (here() ? bring(down, 0, slide) : void down.timing(1, { duration: AWAY, easing: "easeIn" })));
  const by = (most: number) => down.interpolate({ inputRange: [0, 1], outputRange: [0, most] });
  const width = () => Math.min(desk().room.width, 580);
  return (
    <View
      class={`absolute rounded-[8px] ${paper.blue}`}
      style={{
        top: desk().top,
        height: desk().room.height,
        width: width(),
        left: desk().room.left + (desk().room.width - width()) / 2,
        boxShadow: lying(),
        transform: [{ translateY: by(desk().height - desk().top) }, { rotateZ: by(4) }],
      }}
      disabled={!here()}
      accessibilityElementsHidden={!here()}
    >
      <SignIn form={form} />
    </View>
  );
}

/** Makes a primary button as wide as the one with an edge that takes its place. */
const even = "border border-transparent";

/** How far from the edges of the sheet its words begin and end. */
const LEFT = 42;
const sides = "pr-9 pl-[42px]";

/**
 * One page of it. What is asked for stays in view over what helps to answer that. The ways on and back come right after
 * it, and at the end of the sheet is what else there is to know.
 */
function Asks(props: {
  form: SignInForm;
  title: string;
  ready: boolean;
  onGo: () => void;
  asked?: JSX.Element;
  children: JSX.Element;
  end?: JSX.Element;
}) {
  const { form } = props;
  const done = () => form.stamped();
  const what = () => (form.moves ? ".move" : form.again ? ".again" : form.returning() ? ".returning" : "");
  const says = () => {
    if (done()) return t(`signin.stamped${what()}`);
    return form.doing() ? t(`signin.${form.doing()!}`) : form.go();
  };
  const problem = () => form.error()?.problem ?? null;
  /** The user is in their browser, and can come back without having done anything there. */
  const browsing = () => form.doing() === "browsing";
  /** Whether a password is still to be had. The page where it is made is what to press then. */
  const later = () =>
    form.page() === "account" && form.known() && !props.ready && Boolean(form.provider()?.passwordPage);
  effect(() => void (form.doing() && announce(t(`signin.${form.doing()!}`))));
  /** Whether there is room for what else there is to know: over the keyboard of a small screen there may be none. */
  const roomy = signal(true);
  const Title = () => (
    <View class={`min-h-[70px] pt-1.5 ${sides}`}>
      <Text
        role="header"
        maxFontSizeMultiplier={1.15}
        class="pr-14 font-letter text-2xl font-semibold tracking-[-0.01em] text-blue-ink"
      >
        {props.title}
      </Text>
      {props.asked}
    </View>
  );
  const Rest = () => (
    <>
      <View class={`shrink-0 flex-row items-center gap-1.5 pt-2.5 ${sides}`}>
        <Button
          ref={(view) => (form.at.go = view)}
          kind={later() ? "blue" : "primary"}
          class={later() ? "" : even}
          label={says()}
          disabled={!props.ready && !form.working() && !done()}
          onPress={props.onGo}
        />
        <If when={!done()}>
          <Button
            kind="clear"
            label={t(form.atStart() || browsing() ? "cancel" : "back")}
            disabled={form.working() && !browsing()}
            onPress={form.back}
          />
        </If>
      </View>
      {/* Under the button, where the user looks and where it moves nothing. */}
      <If when={form.error()}>
        {(error) => (
          <View class={`shrink-0 flex-row gap-2 pt-4 ${sides}`} role="alert">
            <Lead class="text-sm">
              <Icon name="circle-alert" class="tint-destructive" />
            </Lead>
            <View class="min-w-0 flex-1 gap-1">
              <Text class="select-text text-sm font-medium text-blue-ink">{error().text}</Text>
              <If when={problem()?.kind === "password" || problem()?.kind === "expired" ? problem()!.said : null}>
                {(said) => <Said of={said()} />}
              </If>
              <If when={problem()?.kind === "shut" || problem()?.kind === "stranger"}>
                <View class="flex-row flex-wrap gap-x-4 gap-y-1">
                  <If when={problem()?.kind === "shut" && !form.moves}>
                    <Link label={t("signin.useCode…")} onPress={() => form.show("code")} />
                  </If>
                  {/* A computer that has their mail is to get back to it, and not to somebody without any. */}
                  <If when={!form.again}>
                    <Link label={t(form.moves ? "signin.move.anew" : "signin.anew")} onPress={form.begin} />
                  </If>
                </View>
              </If>
            </View>
          </View>
        )}
      </If>
      <If when={browsing()}>
        <View class={`shrink-0 flex-row flex-wrap gap-x-2 pt-4 ${sides}`}>
          <Text class="min-w-0 shrink text-sm text-blue-ink">{t("signin.browsing.how")}</Text>
          <Link label={t("signin.browsing.again")} onPress={() => void openUrl(form.visiting())} />
        </View>
      </If>
      <If when={form.doing() === "moving"}>
        <Underway />
      </If>
    </>
  );
  return (
    <View class={`flex-1 text-pretty ${low() ? "" : "pb-6"}`} onLayout={(e) => roomy.set(e.bounds.size.height > 440)}>
      {/* Once it is stamped it leaves by itself. */}
      <Crown margin={LEFT} onClose={() => done() || putAway()}>
        <Kind icon={form.moves ? "server" : "mail"}>{t(`signin.title${what()}`)}</Kind>
      </Crown>
      <If when={!low()}>
        <Title />
      </If>
      <Postage
        paid={done()}
        waits={form.working() && !done()}
        class={`${CORNER} ${low() && !done() ? "opacity-0" : ""}`}
      />
      {/* On a low screen all of it is scrolled: over the keyboard there is room for a line. */}
      <Scroll
        class="min-h-0 shrink"
        fadingEdgeLength={{ start: 12, end: low() ? 6 : 24 }}
        // What there is to do first may be long, and is easier to read without a phone's keyboard.
        keyboardDismissMode="on-drag"
        keyboardShouldPersistTaps="handled"
      >
        <If when={low()}>
          <Title />
        </If>
        <View class={`${sides} pt-1 pb-2`}>{props.children}</View>
        <If when={low()}>
          <Rest />
          <View class={`pt-6 pb-6 ${sides}`}>{props.end}</View>
        </If>
      </Scroll>
      <If when={!low()}>
        <Rest />
        <View
          class={`mt-auto shrink-0 pt-4 transition-opacity duration-120 ${sides} ${roomy() ? "" : "pointer-events-none opacity-0"}`}
          disabled={!roomy()}
          accessibilityElementsHidden={!roomy()}
        >
          {props.end}
        </View>
      </If>
    </View>
  );
}

/** How far the mail is that moves to a server. */
function Underway() {
  const share = () => moving()?.share ?? 0;
  const says = () => {
    if (share()) return t("signin.moving.share", { percent: Math.floor(share() * 100) });
    return moving() ? t("signin.moving.account", { email: moving()!.account! }) : t("signin.moving.begin");
  };
  return (
    <View class={`shrink-0 gap-2 pt-5 ${sides}`}>
      <Progress
        value={share() * 100}
        indeterminate={!share()}
        accessibilityLabel={says()}
        trackClass="h-1 overflow-hidden rounded-full bg-blue-ink/20"
        indicatorClass={`h-full rounded-full bg-primary ${share() ? "transition-all duration-240" : "w-1/4 animate-pulse motion-reduce:animate-none"}`}
      />
      <Text class="text-sm text-blue-ink" style={{ fontVariant: ["tabular-nums"] }}>
        {says()}
      </Text>
    </View>
  );
}

/** A sentence with a blank in it to fill in, and under it what there is to say about that. */
function Line(props: {
  ref?: (field: InputRef) => void;
  says: string;
  takes?: keyof typeof keys;
  label?: string;
  value: string;
  onChange: (value: string) => void;
  onSubmit: () => void;
  placeholder?: string;
  masked?: boolean;
  /** Set in letters that all look different, one as wide as the other, with room for all 16 in groups of four. */
  code?: boolean;
  readonly?: boolean;
  autoFocus?: boolean;
  note?: JSX.Element;
  children?: JSX.Element;
}) {
  let line!: ViewRef;
  return (
    <View ref={line} onFocusIn={() => line.reveal({ vertical: "nearest" })}>
      <View class="flex-row flex-wrap items-center gap-x-3">
        <Text class="font-letter text-lg text-blue-ink">{props.says}</Text>
        <View
          class="flex-1 flex-row items-center gap-2 border-b border-blue-ink/65 focus-within:border-primary"
          // On a phone an address has the whole width. What is shorter stays behind its words.
          style={{ minWidth: props.code ? 208 * fontScale() : props.takes === "address" ? 240 : 200 }}
        >
          <Input
            ref={props.ref}
            accessibilityLabel={props.label ?? props.says}
            value={props.value}
            onChange={(e) => props.onChange(e.value)}
            onSubmit={() => props.onSubmit()}
            // What comes of it may be that the user has to correct it, so the focus stays.
            submitBehavior="submit"
            placeholder={props.placeholder}
            masked={props.masked}
            readonly={props.readonly}
            autoFocus={props.autoFocus}
            autoCorrect={false}
            autoCapitalize="none"
            returnKeyType="go"
            {...(props.takes && keys[props.takes])}
            class={`h-11 min-w-0 flex-1 text-blue-ink caret-primary placeholder:text-blue-ink/85 ${props.code ? "font-mono text-lg" : "font-letter text-xl"}`}
          />
          {props.children}
        </View>
      </View>
      <If when={props.note}>
        <View class="pt-2 pb-3.5">{props.note}</View>
      </If>
    </View>
  );
}

/** What there is to say about a line, under it. */
const Note = (props: { icon?: IconName; bad?: boolean; children: string }) => (
  <View class="flex-row items-start gap-1.5" role={props.bad ? "alert" : undefined}>
    <If when={props.icon}>
      <Lead class="text-sm">
        <Icon name={props.icon!} class={props.bad ? "tint-destructive" : "tint-blue-ink"} />
      </Lead>
    </If>
    <Text class={`min-w-0 flex-1 text-sm ${props.bad ? "font-medium text-blue-ink" : "text-blue-ink/85"}`}>
      {props.children}
    </Text>
  </View>
);

/** Something to press among the words, as high as they are. */
const Link = (props: { label: string; onPress: () => void }) => (
  <View
    role="button"
    accessibilityLabel={props.label}
    onPress={props.onPress}
    hitSlop={4}
    class={`relative -left-1.5 self-start rounded-[6px] px-1.5 active:opacity-70 ${focus}`}
  >
    <Text class="text-sm font-medium text-blue-ink underline decoration-blue-ink/40 underline-offset-[3px] hover:decoration-blue-ink">
      {props.label}
    </Text>
  </View>
);

/** A line that shows what is under it, or puts that away again. */
const Unfold = (props: { label: string; open: Signal<boolean> }) => (
  <View
    role="button"
    accessibilityLabel={props.label}
    accessibilityState={{ expanded: props.open() }}
    onPress={() => props.open.update((on) => !on)}
    hitSlop={4}
    class={`flex-row items-center gap-1 self-start rounded-[4px] ${focus}`}
  >
    <Icon name={props.open() ? "chevron-down" : "chevron-right"} class="size-3.5 tint-blue-ink" />
    <Text class="text-sm text-blue-ink">{props.label}</Text>
  </View>
);

function Mailbox(props: { form: SignInForm }) {
  const { form } = props;
  const invited = () => form.keeper()?.open === false && !form.returning();
  return (
    <Asks
      form={form}
      title={t("signin.hail")}
      ready={form.ready()}
      onGo={form.submit}
      asked={
        <View class="mt-2.5 pb-3">
          <If
            when={form.account}
            else={
              <Line
                ref={(field) => (form.at.address = field)}
                says={t("signin.mine")}
                takes="address"
                autoFocus
                readonly={form.working()}
                placeholder={t("signin.example")}
                value={form.email()}
                onChange={form.write}
                onSubmit={form.submit}
              />
            }
          >
            <View class="min-h-11 flex-row flex-wrap items-center gap-x-3">
              <Text class="font-letter text-lg text-blue-ink">{t("signin.mine")}</Text>
              <Text class="min-w-0 flex-1 select-text truncate font-letter text-xl text-blue-ink">{form.email()}</Text>
            </View>
          </If>
          {/* As high as all that can be here before the address is known, so that the button under it stays put. */}
          <View class={`pt-2 ${form.known() ? "" : "min-h-[68px]"}`}>
            <About form={form} />
          </View>
        </View>
      }
      end={
        <If when={!form.known()}>
          <Kept form={form} />
        </If>
      }
    >
      <If when={form.known()}>
        <Known form={form} invited={invited()} />
        <If when={form.keeper()}>
          <Kept form={form} />
        </If>
      </If>
    </Asks>
  );
}

/** Under the address: which services there are, how it may end, and then whose it is or what is wrong with it. */
function About(props: { form: SignInForm }) {
  const { form } = props;
  const said = (): { text: string; icon?: IconName; bad?: boolean } => {
    const provider = form.provider();
    const refused = form.account?.error;
    if (refused?.kind === "password") {
      const service = provider ? serviceOf(provider) : (refused.host ?? "");
      return {
        text: spaced(t("signin.expired", { service, code: codeOf(provider) })),
        icon: "circle-alert",
        bad: true,
      };
    }
    if (refused?.kind === "expired") return { text: explain(refused), icon: "circle-alert", bad: true };
    if (form.here()) return { text: t("signin.here"), icon: "circle-alert", bad: true };
    if (provider) return { text: serviceOf(provider), icon: "circle-check" };
    if (form.lost() && form.byHand()) return { text: t("signin.server.note") };
    if (form.lost()) return { text: t("signin.lost", { domain: form.domain() }), icon: "circle-alert", bad: true };
    return { text: form.account ? "" : t(form.returning() ? "signin.hint.returning" : "signin.hint") };
  };
  return (
    <If
      when={form.endings().length}
      else={
        <>
          <Note icon={said().icon} bad={said().bad}>
            {said().text}
          </Note>
          <If when={form.lost() && !form.byHand()}>
            <View class="mt-1 ml-[22px]">
              <Link label={t("signin.byHand")} onPress={form.setByHand} />
            </View>
          </If>
        </>
      }
    >
      <View class="flex-row flex-wrap gap-1.5">
        <Each of={form.endings()} key={(domain) => domain}>
          {(domain) => <Button small kind="blue" label={`@${domain()}`} onPress={() => form.end(domain())} />}
        </Each>
      </View>
    </If>
  );
}

/** What is asked for once the address is settled. */
function Known(props: { form: SignInForm; invited: boolean }) {
  const { form } = props;
  const { opacity } = createMotion({ enter: "fadeIn", duration: 160 });
  return (
    <View style={{ opacity }}>
      <If when={props.invited}>
        <Line
          says={t("signin.invitation")}
          code
          readonly={form.working()}
          value={form.invitation()}
          onChange={form.invitation.set}
          onSubmit={form.submit}
          note={<Note>{t(form.place() === "official" ? "signin.invitation.full" : "signin.invitation.note")}</Note>}
        />
      </If>
      <If when={form.atMicrosoft()} else={<Password form={form} />}>
        <AtMicrosoft form={form} />
      </If>
    </View>
  );
}

/** What there is to know before signing in on a page at Microsoft. */
function AtMicrosoft(props: { form: SignInForm }) {
  return (
    <View class="mb-3 gap-3 rounded-[12px] bg-paper/50 px-4 pt-3.5 pb-4 ring-1 ring-blue-line">
      <Text class="text-sm text-blue-ink">{t(touch ? "how.microsoft.touch" : "how.microsoft")}</Text>
      <If when={props.form.provider()?.approval}>
        {(link) => <Approval says={t("how.microsoft.approval")} link={link()} />}
      </If>
    </View>
  );
}

/** What to do if it does not go that way, and what leads there. */
const Otherwise = (props: { says: string; leads: string; onPress: () => void }) => (
  <View class="flex-row flex-wrap gap-x-2">
    <Text class="min-w-0 shrink text-sm text-blue-ink">{props.says}</Text>
    <Link label={props.leads} onPress={props.onPress} />
  </View>
);

/** What a company's administrator needs to let Lihua in. */
function Approval(props: { says: string; link: string }) {
  const { copied, copy } = copying(() => props.link);
  return <Otherwise says={props.says} leads={t(copied() ? "said.copied.quietly" : "act.copyLink")} onPress={copy} />;
}

/** The password, before it where one is had that a service makes for one app, and after it the name. */
function Password(props: { form: SignInForm }) {
  const { form } = props;
  /** Nobody knows a password by heart that is made for one app, so it can be read while it is filled in. */
  const page = () => form.provider()?.passwordPage ?? null;
  const said = (): { text: string; icon?: IconName } => {
    const count = lengthOf(form.password());
    const all = wholeOf(form.provider());
    if (all && count === all) return { text: t("signin.whole", { all }), icon: "circle-check" };
    if (all && count) return { text: t(count < all ? "signin.count" : "signin.over", { count, all }) };
    const keeper = form.keeper() ?? following();
    return { text: keeper ? t("signin.keychain.server", { host: hostOf(keeper.server) }) : t("signin.keychain") };
  };
  // Whoever comes back from the page has the code to paste.
  let fetching = false;
  effect(() => {
    if (lifecycle() !== "active" || !fetching) return;
    fetching = false;
    form.at.password?.focus();
  });
  const paste = async () => {
    form.fill((await Clipboard.readText()).trim());
    form.at.password?.focus();
  };
  // Until it is there the steps are what counts, and then what comes after it.
  let rest!: ViewRef;
  effect(() => void (form.password() && rest.reveal({ vertical: "nearest" })));
  return (
    <>
      <If when={page()}>
        <Steps
          form={form}
          of={form.provider()!}
          onOpen={() => {
            fetching = true;
            void openUrl(page()!);
          }}
        />
      </If>
      <If when={form.lost()}>
        <ServerFields form={form} />
      </If>
      <View ref={rest}>
        <Line
          ref={(field) => (form.at.password = field)}
          says={spaced(t("signin.is", { code: codeOf(form.provider()) }))}
          label={codeOf(form.provider())}
          takes="password"
          masked={!page()}
          code={page() !== null}
          readonly={form.working()}
          value={form.password()}
          onChange={form.fill}
          onSubmit={form.submit}
          note={<Note icon={said().icon}>{said().text}</Note>}
        >
          <If when={page() && !form.password()}>
            <Button small kind="blue" label={t("signin.paste")} onPress={paste} />
          </If>
        </Line>
        <If when={!form.lost() && !(page() && form.sure())}>
          <ServerFields form={form} />
        </If>
        <If when={!form.account && !form.returning()}>
          <Signed form={form} />
        </If>
      </View>
    </>
  );
}

/** What such a password is, and how to get one, in the words of the page that it is made on. */
function Steps(props: { form: SignInForm; of: Provider; onOpen: () => void }) {
  const { form } = props;
  const words = () => props.of.words ?? "other";
  const service = () => ({ service: serviceOf(props.of) });
  const steps = () => t(`how.${words()}.steps`).split("\n");
  /** Google has none for everybody, and those who get none want to know why. */
  const stuck = signal(false);
  return (
    <View class="mb-3 gap-3 rounded-[12px] bg-paper/50 px-4 pt-3.5 pb-4 ring-1 ring-blue-line">
      <Text class="text-sm text-blue-ink">{spaced(t(`how.${words()}`, service()))}</Text>
      <Each of={steps()}>
        {(step, at) => (
          <View class="flex-row items-start gap-2.5">
            <If when={steps().length > 1}>
              <Lead class={at() ? "text-sm" : "h-9"}>
                <View class="min-h-5 min-w-5 items-center justify-center rounded-full bg-blue-ink/10">
                  <Text class="text-xs font-semibold text-blue-ink">{String(at() + 1)}</Text>
                </View>
              </Lead>
            </If>
            <View class="min-w-0 flex-1 flex-row flex-wrap items-center gap-x-3 gap-y-1.5">
              <If when={at() === 0}>
                <Button
                  ref={(view) => (form.at.opener = view)}
                  kind={form.password() ? "blue" : "primary"}
                  class={form.password() ? "" : even}
                  icon="external-link"
                  label={spaced(t(`how.${words()}.open`, service()))}
                  onPress={props.onOpen}
                />
              </If>
              <Text class="min-w-[200px] flex-1 text-sm text-blue-ink">{step()}</Text>
            </View>
          </View>
        )}
      </Each>
      <If when={words() === "google"}>
        <Unfold label={t("how.google.stuck")} open={stuck} />
        <If when={stuck()}>
          <Otherwise
            says={t("how.google.stuck.first")}
            leads={t("how.google.stuck.first.open")}
            onPress={() => void openUrl("https://g.co/2sv")}
          />
          <If when={props.of.approval} else={<Text class="text-sm text-blue-ink">{t("how.google.stuck.own")}</Text>}>
            {(link) => <Approval says={t("how.google.stuck.company")} link={link()} />}
          </If>
        </If>
      </If>
    </View>
  );
}

/** The name that will be on the letters: another line, or at the right where a Chinese letter has it. */
function Signed(props: { form: SignInForm }) {
  const { form } = props;
  let whole!: ViewRef;
  return (
    <If
      when={chinese()}
      else={
        <Line
          ref={(field) => (form.at.name = field)}
          says={t("signin.signed")}
          takes="name"
          label={t("signin.signed.label")}
          placeholder={t("signin.signed.label")}
          readonly={form.working()}
          value={form.name()}
          onChange={form.name.set}
          onSubmit={form.submit}
          note={<Note>{t("signin.signed.note")}</Note>}
        />
      }
    >
      <View ref={whole} class="mt-1 items-end pb-3.5" onFocusIn={() => whole.reveal({ vertical: "nearest" })}>
        <View class="max-w-full flex-row items-center gap-3">
          <Text class="font-letter text-lg text-blue-ink">{t("signin.signed")}</Text>
          {/* Without a width it has room for twenty digits, in every text size. */}
          <Input
            ref={(field) => (form.at.name = field)}
            accessibilityLabel={t("signin.signed.label")}
            value={form.name()}
            onChange={(e) => form.name.set(e.value)}
            onSubmit={() => void form.submit()}
            submitBehavior="submit"
            placeholder={t("signin.signed.label")}
            readonly={form.working()}
            autoCorrect={false}
            returnKeyType="go"
            {...keys.name}
            class="h-11 min-w-0 shrink border-b border-blue-ink/65 text-right font-letter text-xl text-primary caret-primary placeholder:text-blue-ink/85 focus:border-primary"
          />
        </View>
        <Text class="pt-2 text-right text-sm text-blue-ink/85">{t("signin.signed.note")}</Text>
      </View>
    </If>
  );
}

/** How else to get in, and where the mail is going to be kept. */
function Kept(props: { form: SignInForm }) {
  const { form } = props;
  const keeper = () => form.keeper();
  const show = (page: "code" | "place") => () => !form.working() && form.show(page);
  return (
    <View class="gap-4">
      <If when={form.returning()}>
        <Aside
          icon="monitor-smartphone"
          says={t("signin.returning")}
          leads={t("signin.useCode…")}
          onPress={show("code")}
        />
      </If>
      <If when={form.first()}>
        <Aside
          icon={keeper() ? "server" : DEVICE}
          says={keeper() ? t("signin.kept.server", { host: hostOf(keeper()!.server) }) : t("signin.kept")}
          leads={t("signin.kept.change…")}
          onPress={show("place")}
        />
      </If>
    </View>
  );
}

/** What else there is to know, and where that leads. */
const Aside = (props: { icon: IconName; says: string; leads: string; onPress: () => void }) => (
  <View class="flex-row items-start gap-2">
    <Lead class="text-sm">
      <Icon name={props.icon} class="tint-blue-ink" />
    </Lead>
    <View class="min-w-0 flex-1 flex-row flex-wrap gap-x-2">
      <Text class="min-w-0 shrink text-sm text-blue-ink/85">{props.says}</Text>
      <Link label={props.leads} onPress={props.onPress} />
    </View>
  </View>
);

/** Asks where the mail is to be kept, as an RSS reader does: on a server, or on this computer alone. */
function Where(props: { form: SignInForm }) {
  const { form } = props;
  const { place, typed } = form;
  return (
    <Asks
      form={form}
      title={t("signin.place")}
      ready={place() !== "own" || typed().trim() !== ""}
      onGo={form.keep}
      end={
        <If when={!form.moves}>
          <Aside
            icon="monitor-smartphone"
            says={t("signin.elsewhere")}
            leads={t("signin.elsewhere…")}
            onPress={form.comeBack}
          />
        </If>
      }
    >
      {/* Return goes on with the one that has the focus, as it does from a field. */}
      <View class="mt-2" onKeyDown={(e) => e.key === "Enter" && !e.repeat && void form.keep()}>
        <RadioGroup axis="vertical" accessibilityLabel={t("signin.place")} class="gap-2.5">
          <Choice form={form} place="official" icon="cloud" />
          <If when={!form.moves}>
            <Choice form={form} place="here" icon={DEVICE} />
          </If>
          <Choice form={form} place="own" icon="server" />
        </RadioGroup>
      </View>
      <If when={place() === "own"}>
        <View class="pt-3.5">
          <Line
            ref={(field) => (form.at.server = field)}
            says={t("signin.address")}
            takes="server"
            autoFocus
            readonly={form.working()}
            placeholder="lihua.example.com"
            value={typed()}
            onChange={typed.set}
            onSubmit={form.keep}
            note={<Note>{t("signin.address.note")}</Note>}
          />
        </View>
      </If>
    </Asks>
  );
}

/** One place for the mail, and what comes with it. */
function Choice(props: { form: SignInForm; place: Place; icon: IconName }) {
  const { place, working } = props.form;
  const note = () =>
    touch && props.place === "here" ? "place.here.note.touch" : (`place.${props.place}.note` as const);
  return (
    <Radio
      ref={(view) => place() === props.place && (props.form.at.place = view)}
      checked={place() === props.place}
      disabled={working()}
      onChange={() => place.set(props.place)}
      class={`group flex-row gap-3 rounded-[12px] border border-blue-ink/30 px-4 py-3.5 transition-colors duration-120 hover:bg-paper/30 checked:border-primary checked:!bg-paper/50 ${focus}`}
    >
      <Lead class="text-sm">
        <Icon name={props.icon} class="size-[18px] tint-blue-ink group-checked:tint-primary" />
      </Lead>
      <View class="min-w-0 flex-1 gap-1">
        <View class="flex-row flex-wrap gap-x-2">
          <Text class="text-sm font-medium text-blue-ink">{t(`place.${props.place}`)}</Text>
          <If when={props.place === "official"}>
            <Text class="text-sm text-blue-ink/85">{t("place.recommended")}</Text>
          </If>
        </View>
        <Text class="text-sm text-blue-ink/85">{t(note())}</Text>
      </View>
    </Radio>
  );
}

/** Asks once more before the server gets all there is, and the passwords with it. */
function Move(props: { form: SignInForm }) {
  const { form } = props;
  const { invitation, keeper, working } = form;
  const host = () => hostOf(keeper()!.server);
  const invited = () => !keeper()!.open;
  const emails = () => listed(accounts().map(({ email }) => email));
  return (
    <Asks
      form={form}
      title={t("signin.hail")}
      ready={!invited() || invitation().trim() !== ""}
      onGo={form.move}
      asked={
        <Text class="mt-3.5 pb-2 font-letter text-lg text-blue-ink">{t("signin.move.please", { host: host() })}</Text>
      }
    >
      <If when={invited()}>
        <Line
          says={t("signin.invitation")}
          code
          autoFocus
          readonly={working()}
          value={invitation()}
          onChange={invitation.set}
          onSubmit={form.move}
          note={<Note>{t("signin.move.invitation")}</Note>}
        />
      </If>
      <View class="mt-1 gap-2.5">
        <Note icon="mail">{t("signin.move.all")}</Note>
        <Note icon="key-round">{t("signin.move.passwords", { host: host(), emails: emails() })}</Note>
        <Note icon="clock">{t("signin.move.time")}</Note>
      </View>
    </Asks>
  );
}

/** Asks for the code that another device shows. */
function Code(props: { form: SignInForm }) {
  const { form } = props;
  let field!: OtpInputRef;
  // Its native field is there with the first frame; before that it takes no focus.
  effect(() => void (form.given() || requestAnimationFrame(() => field.focus())));
  const typed = touch ? "signin.code.note.touch" : "signin.code.note";
  const note = () => (form.given() ? "signin.given.note" : typed);
  return (
    <Asks
      form={form}
      title={t(form.given() ? "signin.given" : "signin.code")}
      ready={form.code().length === 10}
      onGo={form.link}
    >
      <Text class="mt-3 text-sm text-blue-ink/85">{t(note(), { host: hostOf(form.keeper()!.server) })}</Text>
      <OtpInput
        ref={field}
        length={10}
        groups={2}
        validationType="alphanumeric"
        accessibilityLabel={t("signin.code.label")}
        value={form.code()}
        onChange={(e) => form.code.set(e.value)}
        onComplete={() => void form.link()}
        class="mt-6 w-full max-w-[348px] flex-row gap-4"
        groupClass="flex-1 flex-row gap-1"
        cellClass="h-10 flex-1 items-center justify-center rounded-[8px] border border-blue-ink/65 bg-paper/50 font-mono text-lg text-blue-ink focus:ring-2 focus:ring-ring"
        caretClass="h-5 w-px bg-blue-ink"
      />
    </Asks>
  );
}

/** The servers of a mailbox nobody knows. Those of one that is here already are only shown when asked for. */
function ServerFields(props: { form: SignInForm }) {
  const { form } = props;
  const open = () => form.lost() || form.serverOpen();
  const change = (what: Partial<Hosts>) => form.chosen.set({ ...form.server()!, ...what });
  return (
    <View class="mb-3 gap-3">
      <If when={!form.lost()}>
        <Unfold label={t("signin.server")} open={form.serverOpen} />
      </If>
      <If when={open() && form.server()}>
        <View class="gap-3 rounded-[12px] bg-paper/50 px-4 pt-3.5 pb-4 ring-1 ring-blue-line">
          <EndpointFields
            label={t("signin.imap")}
            at={form.server()!.imap}
            onHost={(field) => (form.at.imap = field)}
            onChange={(imap) => change({ imap })}
            onSubmit={form.submit}
          />
          <EndpointFields
            label={t("signin.smtp")}
            at={form.server()!.smtp}
            onHost={(field) => (form.at.smtp = field)}
            onChange={(smtp) => change({ smtp })}
            onSubmit={form.submit}
          />
          <Labeled label={t("signin.username")}>
            <Field
              label={t("signin.username")}
              takes="address"
              value={form.server()!.username}
              onChange={(username) => change({ username })}
              onSubmit={form.submit}
            />
          </Labeled>
        </View>
      </If>
    </View>
  );
}

function EndpointFields(props: {
  label: string;
  at: Endpoint;
  onHost: (field: InputRef) => void;
  onChange: (at: Endpoint) => void;
  onSubmit: () => void;
}) {
  const change = (what: Partial<Endpoint>) => props.onChange({ ...props.at, ...what });
  /** The two servers have the same fields, so each says which one it is for. */
  const name = (field: string) => `${props.label} ${field}`;
  return (
    <Labeled label={props.label}>
      {/* The larger letters for fingers leave too little room for the host beside the others. */}
      <View class="flex-row flex-wrap items-center gap-2">
        <Field
          ref={props.onHost}
          class={touch ? "w-full" : "min-w-0 flex-1"}
          label={name(t("signin.host"))}
          takes="server"
          placeholder="mail.example.com"
          value={props.at.host}
          onChange={(host) => change({ host: host.trim() })}
          onSubmit={props.onSubmit}
        />
        <Field
          class={touch ? "w-20" : "w-[60px]"}
          label={name(t("signin.port"))}
          takes="number"
          value={String(props.at.port || "")}
          onChange={(port) => change({ port: Math.min(Number(port.replace(/\D/g, "").slice(0, 5)), 65535) })}
          onSubmit={props.onSubmit}
        />
        <Select
          label={name(t("signin.security"))}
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
