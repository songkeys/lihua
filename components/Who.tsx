// People, wherever a letter names them: pressing on one shows who that is and what can be done about them.
import { computed, type JSX, signal, Text, untracked, View, type ViewRef } from "nsh";
import { Popover, Sheet } from "nsh/base";
import { t } from "nsh/i18n";
import { EDGE, small } from "../src/desk";
import { finding } from "../src/enclosures";
import { choosePicture, OWN, onStamp, removePicture } from "../src/faces";
import { copying } from "../src/files";
import { writeTo } from "../src/letters";
import { attempt, block, caught, Here, isUser, prioritize, take, welcome } from "../src/mail";
import { type Company, engine, type Message, type Person } from "../src/native";
import { lettersOf } from "../src/search";
import { aloud, human, nameOf, people, spaced } from "../src/text";
import { showMain, windowHere } from "../src/windows";
import { card } from "../ui/below";
import { Button, IconButton } from "../ui/Button";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { popup } from "../ui/Select";
import { Tip } from "../ui/Tip";
import { rowText, touch } from "../ui/touch";
import { Face, Stamp } from "./Stamp";

export const named = (person: Person) => (isUser(person.address) ? t("you") : nameOf(person));

/** What stands for somebody. Pressing it shows their card. It takes no more room than what is in it. */
export function Who(props: {
  ref?: (view: ViewRef) => void;
  is: Person;
  label?: string;
  class?: string;
  children: JSX.Element;
}) {
  const open = signal(false);
  let name: ViewRef | undefined;
  const around = "-mx-1.5 -my-0.5 max-w-full shrink";
  const turn = (e: { open: boolean }) => open.set(e.open);
  const Name = (it: { onPress?: () => void }) => (
    <View
      ref={(view) => {
        name = view;
        props.ref?.(view);
      }}
      role="button"
      accessibilityLabel={props.label ?? aloud(...new Set([named(props.is), props.is.address]))}
      onPress={it.onPress}
      hitSlop={touch ? 10 : 0}
      class={`max-w-full flex-row items-center rounded-[7px] px-1.5 py-0.5 transition-colors duration-120 hover:bg-hover active:bg-press ${focus} ${props.class ?? ""}`}
    >
      {props.children}
    </View>
  );
  if (untracked(small))
    return (
      <View class={around}>
        <Name onPress={() => open.set(true)} />
        <Sheet open={open()} onOpenChange={turn} closeOnSwipe {...card()}>
          <Card of={props.is} by={() => name} onDone={() => open.set(false)} />
        </Sheet>
      </View>
    );
  return (
    <Popover
      class={around}
      open={open()}
      onOpenChange={turn}
      align="start"
      offset={6}
      margin={EDGE}
      popupClass={`${popup} w-80`}
      popupStartingClass="opacity-0 scale-[0.98]"
      popupEndingClass="opacity-0"
      popupMacos={{ backdrop: { material: "menu", blending: "behindWindow" } }}
      trigger={<Name />}
    >
      <Card of={props.is} by={() => name} onDone={() => open.set(false)} />
    </Popover>
  );
}

type Deed = { label: string; icon: IconName; run: () => void };

function Card(props: { of: Person; by: () => ViewRef | undefined; onDone: () => void }) {
  const { name, address } = props.of;
  const window = windowHere();
  const files = engine.filesWith(address);
  const { received = 0, sent = 0, standing, kind } = engine.contact(address) ?? {};
  const own = isUser(address);
  const open = Here().open();
  /** The conversation that lies open, if it is from them. What they are is seen there, and it goes where they do. */
  const thread = open?.thread.address === address ? open.thread : undefined;
  const person = human(kind ?? thread?.kind ?? "person");
  const doubtful = thread && caught(thread);
  const waits = received > 0 && standing === "new";
  const first = standing === "priority";
  const company = engine.company(address);
  const decide =
    (to: "welcome" | "block", everybody = "") =>
    () => {
      if (thread) return { welcome, block }[to]([thread], everybody);
      const name = nameOf(everybody ? { name: "", address: everybody } : props.of);
      attempt(() => engine[to](everybody || address), spaced(t(`said.${to}`, { name })));
    };
  /** The same for all who write from there. */
  const decideAll = (to: "welcome" | "block", { domain }: Company): Deed => ({
    label: t(`act.${to}.all`, { domain }),
    icon: to === "block" ? "shield-ban" : "shield-check",
    run: decide(to, `@${domain}`),
  });
  const face = own ? OWN : address;
  const picture = (): Deed[] => [
    { label: t("who.picture…"), icon: "image", run: () => void choosePicture(face) },
    ...(onStamp(face)
      ? [{ label: t("who.picture.none"), icon: "x", run: () => void removePicture(face) } as const]
      : []),
  ];
  const deeds = (): Deed[] => [
    ...(waits ? [] : [{ label: t("who.write"), icon: "square-pen", run: () => writeTo(props.of) } as const]),
    ...(received || sent
      ? [
          {
            label: t("who.mail"),
            icon: "search",
            run: () => {
              take({ words: "", filters: [lettersOf(props.of, received ? "from" : "to")] });
              showMain();
            },
          } as const,
        ]
      : []),
    ...(files.length
      ? [
          {
            label: t("who.files"),
            icon: "paperclip",
            run: () => finding.set({ files, person: props.of, window, by: props.by(), side: "bottom" }),
          } as const,
        ]
      : []),
    ...(waits || standing === "blocked"
      ? [{ label: t("act.welcome"), icon: "user-round-check", run: decide("welcome") } as const]
      : []),
    ...(company?.blocked ? [decideAll("welcome", company)] : []),
    ...((received || sent) && !waits && standing !== "blocked"
      ? [
          {
            label: t(first ? "act.deprioritize" : "act.prioritize"),
            icon: first ? "star-off" : "user-round-star",
            run: () => prioritize(address, !first),
          } as const,
        ]
      : []),
    ...(received && standing !== "blocked"
      ? [{ label: t("act.block"), icon: "ban", run: decide("block") } as const]
      : []),
    ...(company && !company.blocked && (received || standing === "blocked") ? [decideAll("block", company)] : []),
    ...(person && !doubtful ? picture() : []),
  ];
  const said = () => {
    if (own) return t("who.own");
    if (standing === "blocked") return company?.blocked ? t("who.blocked.all", company) : t("who.blocked");
    const [came, went] = [received && t("who.received", { count: received }), sent && t("who.sent", { count: sent })];
    return aloud(came, went) || t("who.nothing");
  };
  const { copied, copy } = copying(() => address);
  return (
    <View accessibilityLabel={nameOf(props.of)} class={small() ? "p-2.5" : ""}>
      <View class={`flex-row gap-3.5 ${touch ? "px-3.5 pt-3.5 pb-4" : "px-2.5 pt-2.5 pb-3"}`}>
        <If
          when={own || person}
          else={<Face machine of={address} name={nameOf(props.of)} doubtful={doubtful} size={48} />}
        >
          <If
            when={own}
            else={<Stamp of={address} name={nameOf(props.of)} doubtful={doubtful} class="w-12 rotate-3" />}
          >
            <Stamp of={OWN} class="w-12 rotate-3" />
          </If>
        </If>
        <View class="min-w-0 flex-1">
          <If when={name}>
            <Text class="text-base font-semibold text-popover-foreground select-text">{name}</Text>
          </If>
          <View class="flex-row items-center gap-0.5">
            <Text class="min-w-0 shrink text-sm text-popover-foreground select-text">{address}</Text>
            <IconButton
              small
              icon={copied() ? "check" : "copy"}
              iconClass={copied() ? "tint-done" : undefined}
              label={t(copied() ? "said.copied.quietly" : "act.copyAddress")}
              onPress={copy}
              class="-my-1"
            />
          </View>
          <Text class="mt-0.5 text-small text-muted-foreground">{said()}</Text>
        </View>
      </View>
      <View class={`border-t border-border ${touch ? "pt-1.5" : "pt-1"}`}>
        <Each of={own ? picture() : deeds()} key={({ icon }) => icon}>
          {(deed) => (
            <View
              role="button"
              accessibilityLabel={deed().label}
              onPress={() => {
                props.onDone();
                deed().run();
              }}
              class={`flex-row items-center hover:bg-selected active:bg-press ${focus} ${touch ? "min-h-[46px] gap-3.5 rounded-[18px] px-3.5 py-2" : "min-h-8 gap-2.5 rounded-[7px] px-2.5 py-1"}`}
            >
              <Icon name={deed().icon} class={`tint-popover-foreground ${touch ? "size-5" : "size-4"}`} />
              <Text class={`min-w-0 shrink ${rowText} text-popover-foreground`}>{deed().label}</Text>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}

/** How many show before one wants to see all. */
const FEW = 8;

/** Whom a letter went to, unless that is only the user, and the way to everybody it names. It is `bare` where one reads that already. */
export function Toward(props: { of: Message; bare?: boolean; open: boolean; onPress: () => void }) {
  const says = () => {
    const { to, cc, meeting } = props.of;
    const them = [...to, ...cc];
    if (props.bare || meeting || them.every(({ address }) => isUser(address))) return "";
    return spaced(t("who.toward", { names: people(them.map(named)) }));
  };
  const ink = () => (props.of.outgoing ? "text-blue-ink/85" : "text-muted-foreground");
  return (
    <View
      role="button"
      accessibilityLabel={aloud(says(), t("who.all"))}
      accessibilityState={{ expanded: props.open }}
      tooltip={props.open ? undefined : <Tip label={t("who.all")} />}
      onPress={props.onPress}
      class={`min-w-6 shrink flex-row items-center justify-center gap-1 rounded-full px-1.5 py-1 transition-colors duration-120 hover:bg-hover active:bg-press ${focus}`}
    >
      <If when={says()}>{(says) => <Text class={`min-w-0 shrink truncate text-sm ${ink()}`}>{says()}</Text>}</If>
      <Icon
        name="chevron-down"
        class={`size-3.5 transition-transform duration-180 motion-reduce:transition-none ${props.open ? "rotate-180" : ""} ${props.of.outgoing ? "tint-blue-ink/85" : ""}`}
      />
    </View>
  );
}

/** Everybody a letter names, with their addresses, and where an answer goes if that is not to whoever wrote. */
export function People(props: { of: Message; class?: string }) {
  const elsewhere = () => props.of.replyTo.some(({ address }) => address !== props.of.from.address);
  const rows = () =>
    [
      { label: t("who.from"), them: [props.of.from] },
      { label: t("who.replyTo"), them: elsewhere() ? props.of.replyTo : [] },
      { label: t("who.to"), them: props.of.to },
      { label: t("compose.cc"), them: props.of.cc },
      { label: t("compose.bcc"), them: props.of.bcc },
    ].filter(({ them }) => them.length);
  const quiet = () => (props.of.outgoing ? "text-blue-ink/85" : "text-muted-foreground");
  return (
    <View class={`gap-1.5 ${props.class ?? ""}`}>
      <Each of={rows()} key={({ label }) => label}>
        {(row) => {
          const all = signal(false);
          const shown = computed(() => (all() || row().them.length <= FEW + 1 ? row().them : row().them.slice(0, FEW)));
          return (
            <View class="flex-row gap-3">
              <Text class={`text-sm ${elsewhere() ? "min-w-14" : "min-w-9"} ${quiet()}`}>{row().label}</Text>
              <View class="min-w-0 flex-1 flex-row flex-wrap gap-x-5 gap-y-1">
                <Each of={shown()} key={({ address }) => address}>
                  {(who) => (
                    <Who is={who()}>
                      <Text class={`min-w-0 shrink text-sm ${props.of.outgoing ? "text-blue-ink" : "text-foreground"}`}>
                        {named(who())}
                        <If when={named(who()) !== who().address}>
                          <Text class={quiet()}>{`  ${who().address}`}</Text>
                        </If>
                      </Text>
                    </Who>
                  )}
                </Each>
                <If when={row().them.length > shown().length}>
                  <Button
                    small
                    kind="quiet"
                    label={t("meeting.more", { count: row().them.length - shown().length })}
                    onPress={() => all.set(true)}
                    class="-my-1 h-6 px-1.5"
                  />
                </If>
              </View>
            </View>
          );
        }}
      </Each>
    </View>
  );
}
