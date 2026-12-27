import { computed, type JSX, locale, openUrl, signal, Text, View, type ViewRef } from "nsh";
import { TextView } from "nsh/base";
import { t } from "nsh/i18n";
import { OWN } from "../src/faces";
import { openFile } from "../src/files";
import { isUser } from "../src/mail";
import { before, isCalendar, next, often, time } from "../src/meetings";
import type { Answer, Guest, Meeting, Message } from "../src/native";
import { laidOut, openLink, turn } from "../src/reader";
import { aloud, chinese, nameOf } from "../src/text";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { Lead } from "../ui/Lead";
import { asides, lettering, MessageBody } from "./MessageView";
import { Ways } from "./Original";
import { Stamp } from "./Stamp";
import { named, Who } from "./Who";

/**
 * What a letter asks the user to: when, how often and where, who else is asked, and then what it says. `said` is what the
 * user says to it.
 */
export function Invitation(props: { message: Message; among: Message[]; said: Answer | null }) {
  const message = () => props.message;
  const meeting = () => message().meeting!;
  const off = () => meeting().method === "cancel";
  /** What it was before, if this letter changes it. */
  const was = computed(() => (meeting().method === "request" ? before(message(), props.among) : undefined));
  const old = (say: (of: Meeting) => string) => (was() && say(was()!) !== say(meeting()) ? say(was()!) : null);
  const file = () => message().attachments.find(isCalendar);
  /** Whether it is time to go there. */
  const now = () => {
    const { from, to } = next(meeting());
    return !meeting().allDay && Date.now() > from - 15 * 60_000 && Date.now() < to;
  };
  return (
    <>
      <View class={`mt-1 flex-row gap-5 ${off() ? "opacity-60" : ""}`}>
        <Leaf at={next(meeting()).from} more={meeting().repeats !== null} />
        <View class="min-w-0 flex-1 gap-1 pt-0.5">
          <If when={old(time)}>
            {(time) => <Text class="text-base text-faint line-through select-text">{time()}</Text>}
          </If>
          <Text class={`text-lg font-semibold text-foreground select-text ${off() ? "line-through" : ""}`}>
            {time(meeting())}
          </Text>
          <If when={often(meeting())}>{(often) => <Fact icon="repeat">{often()}</Fact>}</If>
          <If when={meeting().one !== null}>
            <Fact icon="repeat">{t("meeting.one")}</Fact>
          </If>
          <If when={meeting().place || old(({ place }) => place)}>
            <Fact icon="map-pin">
              <If when={old(({ place }) => place)}>
                {(place) => <Text class="text-faint line-through">{`${place()}  `}</Text>}
              </If>
              {meeting().place}
            </Fact>
          </If>
          <If when={!off() && (meeting().link || file())}>
            <View class="mt-2 flex-row flex-wrap gap-2">
              <If when={meeting().link}>
                {(link) => (
                  <Button
                    small
                    kind={now() ? "primary" : "plain"}
                    icon="video"
                    label={t("meeting.join")}
                    onPress={() => void openUrl(link())}
                  />
                )}
              </If>
              <If when={file()}>
                {(file) => (
                  <Button small icon="calendar" label={t("meeting.open")} onPress={() => void openFile(file())} />
                )}
              </If>
            </View>
          </If>
        </View>
      </View>
      <If when={meeting().form && meeting().notes}>
        <View class="mt-6">
          <TextView
            html={meeting().notes}
            extensions={asides}
            classes={lettering.person}
            selectable
            onLinkPress={(e) => openLink(e.url, message())}
          />
        </View>
      </If>
      <If when={!meeting().form}>
        <View class="mt-6">
          <MessageBody message={message()} />
        </View>
      </If>
      <If when={meeting().guests.length > 1}>
        <Guests of={meeting()} said={props.said} />
      </If>
      <If when={meeting().form && message().page}>
        <Form message={message()} />
      </If>
    </>
  );
}

/** The letter that a calendar made of all this, for whoever wants to see that too. The way back is where the way there was. */
function Form(props: { message: Message }) {
  const open = () => laidOut(props.message);
  let place!: ViewRef;
  const toggle = () => {
    turn(props.message);
    if (open()) place.reveal({ vertical: "start" });
  };
  return (
    <View ref={place} class="mt-5">
      <Button
        small
        kind="quiet"
        icon={open() ? "chevron-down" : "chevron-right"}
        label={t(open() ? "meeting.letter.hide" : "meeting.letter")}
        onPress={toggle}
        class="-ml-3 self-start"
      />
      <If when={open()}>
        <Ways of={props.message} class="mt-2" />
        <View class="mt-3">
          <MessageBody inset message={props.message} />
        </View>
      </If>
    </View>
  );
}

const Fact = (props: { icon: IconName; children: JSX.Element }) => (
  <View class="flex-row gap-2">
    <Lead class="text-base">
      <Icon name={props.icon} class="size-4 tint-faint" />
    </Lead>
    <Text class="min-w-0 shrink text-base text-pretty text-muted-foreground select-text">{props.children}</Text>
  </View>
);

/** A leaf of a calendar that hangs on the wall, with those of the days to come under it if there are `more`. */
function Leaf(props: { at: number; more: boolean }) {
  const say = (how: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(locale(), how).format(props.at);
  const sheet = "absolute inset-0 rounded-[7px] bg-paper-low ring-1 ring-input";
  return (
    <View class="h-[84px] w-[76px]" accessibilityElementsHidden>
      <If when={props.more}>
        <View class={`${sheet} translate-y-[5px] scale-x-[0.94]`} />
        <View class={`${sheet} translate-y-[2.5px] scale-x-[0.97]`} />
      </If>
      <View class={`${sheet} items-center overflow-hidden`}>
        <View class="h-[22px] w-full items-center justify-center bg-destructive">
          <Text allowFontScaling={false} class="text-[12px]/[16px] font-semibold text-background">
            {say({ month: "short" })}
          </Text>
        </View>
        <Text allowFontScaling={false} class="mt-0.5 font-letter text-[31px]/[36px] font-semibold text-foreground">
          {new Date(props.at).getDate()}
        </Text>
        <Text allowFontScaling={false} class="text-[11px]/[15px] text-muted-foreground">
          {say({ weekday: chinese() ? "long" : "short" })}
        </Text>
      </View>
    </View>
  );
}

const marks = {
  accepted: { icon: "check", class: "bg-done" },
  tentative: { icon: null, class: "bg-pin" },
  declined: { icon: "x", class: "bg-destructive" },
} as const;

/** Whether somebody comes, as a mark that is small enough for the corner of a stamp. */
export function Comes(props: { answer: Answer; class?: string }) {
  const mark = () => marks[props.answer];
  return (
    <View class={`size-3.5 items-center justify-center rounded-full ${mark().class} ${props.class ?? ""}`}>
      <If when={mark().icon} else={<Text class="text-[10px]/[13px] font-bold text-background">?</Text>}>
        {(icon) => <Icon name={icon()} class="size-2.5 tint-background" />}
      </If>
    </View>
  );
}

/** How many of those who are asked show before one wants to see all. */
const FEW = 8;

/** Everybody who is asked, whoever asks them first, and whether they come. The letter may not know that of the user yet. */
function Guests(props: { of: Meeting; said: Answer | null }) {
  const all = signal(false);
  const leads = ({ address }: Guest) => address === props.of.organizer.address;
  const guests = computed(() =>
    props.of.guests
      .map((guest) => (isUser(guest.address) && props.said ? { ...guest, answer: props.said } : guest))
      .sort((a, b) => Number(leads(b)) - Number(leads(a))),
  );
  const shown = () => (all() || guests().length <= FEW + 1 ? guests() : guests().slice(0, FEW));
  const yes = () => guests().filter(({ answer }) => answer === "accepted").length;
  return (
    <View class="mt-6 border-t border-border pt-4">
      <Text class="text-sm text-muted-foreground">{t("meeting.people", { count: guests().length, yes: yes() })}</Text>
      <View class="mt-2.5 flex-row flex-wrap gap-x-5 gap-y-2">
        <Each of={shown()} key={({ address }) => address}>
          {(guest) => (
            <Who
              is={guest()}
              label={aloud(
                named(guest()),
                leads(guest()) && t("meeting.organizer"),
                guest().answer && t(`meeting.comes.${guest().answer!}`),
              )}
              class="gap-2.5"
            >
              <View>
                <If
                  when={isUser(guest().address)}
                  else={<Stamp of={guest().address} name={nameOf(guest())} class="w-6" />}
                >
                  <Stamp of={OWN} class="w-6" />
                </If>
                <If when={guest().answer}>
                  {(answer) => <Comes answer={answer()} class="absolute -right-1.5 -bottom-1 ring-2 ring-paper" />}
                </If>
              </View>
              <Text
                class={`min-w-0 shrink truncate text-sm ${guest().answer ? "text-foreground" : "text-muted-foreground"}`}
              >
                {named(guest())}
                <If when={leads(guest())}>
                  <Text class="text-faint">{`  ${t("meeting.organizer")}`}</Text>
                </If>
              </Text>
            </Who>
          )}
        </Each>
        <If when={guests().length > shown().length}>
          <Button
            small
            kind="quiet"
            label={t("meeting.more", { count: guests().length - shown().length })}
            onPress={() => all.set(true)}
          />
        </If>
      </View>
    </View>
  );
}
