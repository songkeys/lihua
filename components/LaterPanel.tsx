import {
  type Bounds,
  cleanup,
  computed,
  effect,
  fontScale,
  LayoutAnimation,
  linkedSignal,
  locale,
  localeSettings,
  reduceMotion,
  type Signal,
  signal,
  Text,
  View,
  type ViewRef,
  windowSize,
} from "nsh";
import { Calendar, type CalendarEntry, Command, Popover, Radio, RadioGroup, TimeField } from "nsh/base";
import { t } from "nsh/i18n";
import { type Asking, choices, type Time } from "../src/later";
import { engine } from "../src/native";
import { aloud, clock, daysAgo, moment, month, two } from "../src/text";
import { Button, IconButton } from "../ui/Button";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { lightOf } from "./Daylight";

/** Asks for a time next to what it is for. */
export function LaterPanel(props: { asking: Signal<Asking | null> }) {
  const close = () => props.asking.set(null);
  // What was asked stays the same while the panel closes.
  const ask = computed<Asking | null>((before) => props.asking() ?? before ?? null);
  /** Whether it hangs over or under what it is for, and not beside that. */
  const hangs = () => ask()?.side !== "right";

  /** How it lines up with what it hangs from. */
  const align = linkedSignal<"start" | "center" | "end">(() => (ask(), "start"));
  /** Where it reaches past the window, it moves over. */
  const keepIn = ({ origin, size }: Bounds) => {
    // It has a place before it has a height.
    if (!size.height) return;
    const { width, height } = windowSize();
    const out = hangs() ? origin.x + size.width > width : origin.y + size.height > height;
    if (out) align.set(align() === "start" ? "center" : "end");
  };
  // With a letter that has a window of its own, the panel is gone before it can close.
  cleanup(() => lightOf());
  return (
    <Popover
      class="absolute top-[24%] left-1/2 -ml-48"
      open={props.asking() !== null}
      onOpenChange={(e) => !e.open && close()}
      onClose={() => lightOf()}
      onPosition={({ bounds }) => keepIn(bounds)}
      anchor={ask()?.by}
      placement={ask()?.side}
      align={align()}
      offset={10}
      margin={14}
      popupClass="rounded-[18px] bg-popover-solid shadow-2xl ring-1 ring-input transition-[opacity,transform] duration-180 ease-out"
      // As wide as its words need, however large they are.
      popupStyle={{ width: 384 * Math.max(1, fontScale()) }}
      popupStartingClass="opacity-0 scale-[0.98]"
      popupEndingClass="opacity-0 duration-120"
      trigger={<View />}
    >
      {/* Room to grow: while its size changes, the panel is cut off where what is in it ended before. */}
      <View class="pointer-events-none absolute inset-x-0 -inset-y-80" />
      <View class="overflow-hidden rounded-[18px]">
        <Each of={ask() ? [ask()!] : []}>{(ask) => <Question ask={ask()} onClose={close} />}</Each>
      </View>
    </Popover>
  );
}

/** Asks with the times people mean most often, and with a calendar once they look for another one. */
function Question(props: { ask: Asking; onClose: () => void }) {
  const pointing = signal(false);
  const turn = (to: boolean) => () => {
    const fade = { type: "easeOut", property: "opacity" } as const;
    LayoutAnimation.configureNext({
      duration: 220,
      create: fade,
      // For those who want less to move, the panel has its new size at once.
      update: reduceMotion() ? undefined : { type: "easeOut" },
      delete: { ...fade, duration: 90 },
    });
    pointing.set(to);
  };
  return (
    <If when={pointing()} else={<Times ask={props.ask} onPoint={turn(true)} onClose={props.onClose} />}>
      <Dates ask={props.ask} onBack={turn(false)} onClose={props.onClose} />
    </If>
  );
}

const icons: Record<Time["id"], IconName> = {
  today: "clock",
  evening: "moon",
  morning: "sunrise",
  tomorrow: "sunrise",
  weekend: "sofa",
  week: "calendar",
};

type Row = { id: string; label: string; icon: IconName; aside?: string; at?: number; run: () => void };

const ROW = 42;

/** What somebody typed as a time, or why it is none. */
type Reading = number | "gone" | "unknown";
function read(text: string): Reading {
  try {
    return engine.when(text);
  } catch (error) {
    return (error as Error).message.endsWith("passed") ? "gone" : "unknown";
  }
}

function Times(props: { ask: Asking; onPoint: () => void; onClose: () => void }) {
  const { title, note, done, wait } = props.ask;
  const usual: Row[] = [
    ...choices().map(({ id, label, at }): Row => {
      const far = id === "weekend" || id === "week";
      return { id, label, icon: icons[id], aside: far ? moment(at) : clock(at), at, run: () => done(at) };
    }),
    ...(wait
      ? [{ id: "wait", label: t("later.answer"), icon: "reply", aside: t("later.answer.back"), run: wait } as const]
      : []),
    { id: "date", label: t("later.date…"), icon: "calendar-clock", at: tomorrow(), run: props.onPoint },
  ];
  const text = signal("");
  const typed = computed(() => (text().trim() ? read(text()) : null));
  const rows = computed<Row[]>(() => {
    const at = typed();
    if (at === null) return usual;
    return typeof at === "number" ? [{ id: "typed", label: moment(at), icon: "clock", at, run: () => done(at) }] : [];
  });
  /** As long as what is typed cannot be read, the light stays as it is. */
  const show = (row?: Row) => row && lightOf(row.at);
  const run = (row?: Row) => {
    // The calendar starts with the time of its row, which a finger did not point at before.
    if (row?.id === "date") show(row);
    else props.onClose();
    row?.run();
  };
  /** What takes the place of the rows is as high as they are, so that the field stays where it is. */
  const room = { height: usual.length * ROW };
  return (
    <Command
      // What stands at the end of a row is read out with it.
      items={rows().map(({ id, label, aside }) => ({ id, label: aloud(label, aside) }))}
      filterable={false}
      query={text()}
      onQueryChange={({ query }) => {
        text.set(query);
        show(rows()[0]);
      }}
      placeholder={t("later.placeholder")}
      accessibilityLabel={title}
      searchAccessibilityLabel={t("later.type")}
      autoFocus
      onCancel={props.onClose}
      onHighlightChange={({ highlighted }) => show(rows().find(({ id }) => id === highlighted))}
      onSelect={({ id }) => run(rows().find((row) => row.id === id))}
      // Upside down: the times come before the field.
      class="flex-col-reverse"
      footer={
        <View class="flex-row items-start pt-4 pr-3 pb-2 pl-5">
          <View class="min-w-0 flex-1">
            <Text class="text-base font-semibold text-foreground">{title}</Text>
            <If when={note}>
              <Text class="mt-0.5 text-sm text-pretty text-muted-foreground">{note}</Text>
            </If>
          </View>
          <IconButton small icon="x" label={t("close")} shortcut="escape" onPress={props.onClose} class="-mt-0.5" />
        </View>
      }
      listClass="px-2"
      listStyle={room}
      // Alone, the time that was typed need not stand out among others.
      itemClass={`rounded-[10px] px-3 active:bg-press ${typed() === null ? "focus:bg-selected" : ""}`}
      searchBarClass="m-3 mt-2 flex-row items-center rounded-[12px] border border-input pr-1 pl-2"
      searchClass="h-9 flex-1 text-sm text-foreground placeholder:text-muted-foreground"
      searchSuffix={
        <If when={typeof typed() === "number" ? rows()[0] : undefined}>
          {(row) => (
            <Button
              small
              kind="primary"
              label={t("later.ok")}
              of={moment(row().at!, true)}
              onPress={() => run(row())}
            />
          )}
        </If>
      }
      empty={
        // The list is still there, and this lies on it.
        <View>
          <View class="absolute inset-x-0 top-0 items-center justify-center gap-1 px-8" style={room}>
            <Text class="text-base font-medium text-foreground">
              {t(typed() === "gone" ? "later.gone" : "later.unknown")}
            </Text>
            <Text class="text-center text-sm text-muted-foreground">{t("later.like")}</Text>
          </View>
        </View>
      }
      renderItem={({ id }) => {
        const row = usual.find((row) => row.id === id);
        if (!row) return <Understood at={typed} style={room} />;
        return (
          <View class="flex-row items-center gap-3" style={{ minHeight: ROW }}>
            <Icon name={row.icon} />
            <Text class="grow text-sm text-foreground">{row.label}</Text>
            <Text class="min-w-0 shrink truncate text-sm text-muted-foreground">{row.aside ?? ""}</Text>
          </View>
        );
      }}
    />
  );
}

/** What else the day is called: `moment` gives its date or its name, or says that it is tomorrow. */
function alias(at: number) {
  const away = -daysAgo(at);
  const [name, date] = [{ weekday: "long" }, { month: "long", day: "numeric" }] as const;
  const other = away < 2 ? { ...name, ...date } : away < 7 ? date : name;
  return new Intl.DateTimeFormat(locale(), other).format(at);
}

/** What was typed, the way it was understood. */
function Understood(props: { at: () => Reading | null; style: { height: number } }) {
  const at = computed<number>((before = 0) => {
    const now = props.at();
    return typeof now === "number" ? now : before;
  });
  return (
    <View class="items-center justify-center gap-0.5" style={props.style}>
      <Text class="text-2xl font-semibold text-foreground">{moment(at())}</Text>
      <Text class="text-sm text-muted-foreground">{alias(at())}</Text>
    </View>
  );
}

const MINUTE = 60_000;
const iso = (day: Date) => `${day.getFullYear()}-${two(day.getMonth() + 1)}-${two(day.getDate())}`;
const hourOf = (day: Date) => `${two(day.getHours())}:${two(day.getMinutes())}`;

/** The hour each part of the day stands for, here as in what is typed. */
const parts = [
  ["morning", "09:00"],
  ["afternoon", "15:00"],
  ["evening", "19:00"],
] as const;

/** What the calendar starts with. */
const tomorrow = () => new Date().setHours(24 + 9, 0, 0, 0);

/** A day on the calendar and an hour of it, for whoever would rather point than type. */
function Dates(props: { ask: Asking; onBack: () => void; onClose: () => void }) {
  let panel!: ViewRef;
  // The field that had the keyboard is gone. From here, Tab goes through the calendar.
  effect(() => panel.focus());
  // Nothing can be sooner than in a minute.
  const now = new Date(Date.now() + MINUTE);
  const today = iso(now);
  const date = signal(iso(new Date(tomorrow())));
  const gone = (hour: string) => date() === today && hour < hourOf(now);
  /** That hour, or the next one that is still to come today, late in the evening too. */
  const still = (hour: string) => {
    if (!gone(hour)) return hour;
    const next = parts.find(([, hour]) => !gone(hour))?.[1];
    return next ?? (now.getHours() < 22 ? `${now.getHours() + 2}:00` : "23:59");
  };
  let wanted = hourOf(new Date(tomorrow()));
  /** The hour on show: the one that is wanted, as far as the day still has it. Of one that is typed it may be only half. */
  const hour = linkedSignal(() => still(wanted));
  const at = computed(() => new Date(`${date()}T${still(hour())}`).getTime());
  const pick = (day: string) => {
    date.set(day);
    lightOf(at());
  };
  const set = (to: string) => {
    wanted = to;
    hour.set(to);
    lightOf(at());
  };
  /** The month on show: that of the day at first, and another one once the keys have gone on to it. */
  const shown = signal({ year: now.getFullYear(), month: now.getMonth() + 1 });
  /** The same day of another month, or its last one, but none that is gone. */
  const turn = (by: number) => () => {
    const last = new Date(shown().year, shown().month + by, 0);
    const day = iso(new Date(last.getFullYear(), last.getMonth(), Math.min(Number(date().slice(8)), last.getDate())));
    pick(day < today ? today : day);
    // With the first month the button back is out of use, and must not take the keyboard with it.
    if (day.slice(0, 7) === today.slice(0, 7)) panel.focus();
  };
  return (
    <View ref={(view) => (panel = view)} focusable accessibilityLabel={props.ask.title} class="gap-3 px-4 pt-3 pb-4">
      <View>
        <View class="flex-row items-center pl-2.5">
          <Text class="flex-1 text-base font-semibold text-foreground">
            {month(new Date(shown().year, shown().month - 1).getTime())}
          </Text>
          <IconButton
            icon="chevron-left"
            label={t("later.month.before")}
            disabled={shown().year === now.getFullYear() && shown().month === now.getMonth() + 1}
            onPress={turn(-1)}
          />
          <IconButton icon="chevron-right" label={t("later.month.after")} onPress={turn(1)} />
        </View>
        <Calendar
          value={date()}
          onChange={({ value }) => pick(value as string)}
          firstDayOfWeek={localeSettings().firstDayOfWeek % 7}
          disabledMatcher={{ before: today }}
          // Its circles, not its columns, end where everything else does.
          class="-mx-2"
          headerClass="hidden"
          // As high with five weeks as with six, so that nothing else moves from one month to the next.
          bodyClass="h-[254px]"
          monthClass="flex-1 justify-between"
          rowClass="flex-row"
          itemClass="group flex-1 items-center"
          renderItem={(item) => {
            // The calendar's own header is hidden, but it is what knows the month.
            if (item.kind === "monthToggle") shown.set({ year: item.year, month: item.month });
            return item.kind === "weekday" ? <Weekday day={item.value} /> : <Day item={item} />;
          }}
        />
      </View>
      <View class="flex-row flex-wrap items-center justify-between gap-2">
        <RadioGroup axis="horizontal" accessibilityLabel={t("later.hour")} class="flex-row gap-1">
          <Each of={[...parts]} key={([part]) => part}>
            {(part) => (
              <Radio
                checked={hour() === part()[1]}
                disabled={gone(part()[1])}
                onChange={() => set(part()[1])}
                class={`group h-9 justify-center rounded-full px-2.5 transition-colors duration-120 hover:bg-hover active:bg-press checked:!bg-primary disabled:opacity-40 ${focus}`}
              >
                <Text class="text-sm font-medium text-foreground group-checked:text-primary-foreground">
                  {t(`later.part.${part()[0]}`)}
                </Text>
              </Radio>
            )}
          </Each>
        </RadioGroup>
        <TimeField
          value={hour()}
          onChange={({ value }) => set(value)}
          min={date() === today ? hourOf(now) : undefined}
          hourCycle={localeSettings().hourCycle.startsWith("h1") ? "h12" : "h23"}
          accessibilityLabel={t("later.hour")}
          class="h-9 flex-row items-center rounded-[10px] border border-input px-2 focus-within:border-ring"
          segmentClass="rounded-[5px] px-0.5 text-sm text-foreground focus:bg-primary focus:text-primary-foreground"
          separatorClass="text-sm text-muted-foreground"
        />
      </View>
      <View class="flex-row items-center justify-between">
        <Button kind="quiet" label={t("back")} onPress={props.onBack} class="-ml-1.5" />
        <Button
          kind="primary"
          label={props.ask.take(moment(at(), true))}
          onPress={() => {
            props.onClose();
            props.ask.done(at());
          }}
        />
      </View>
    </View>
  );
}

// The first of 2023 was a Sunday.
const Weekday = (props: { day: number }) => (
  <Text class="pt-1 pb-2 text-xs text-muted-foreground">
    {new Intl.DateTimeFormat(locale(), { weekday: "narrow" }).format(new Date(2023, 0, 1 + props.day))}
  </Text>
);

function Day(props: { item: CalendarEntry }) {
  const { today, outside, value } = props.item;
  return (
    <View
      class={`my-px size-[36px] items-center justify-center rounded-full transition-colors duration-120 group-hover:bg-hover group-active:bg-press group-disabled:bg-transparent group-selected:!bg-primary group-focus-visible:outline-2 group-focus-visible:outline-offset-1 group-focus-visible:outline-ring ${today ? "border-[1.5px] border-primary" : ""}`}
    >
      <Text
        class={`text-sm group-selected:text-primary-foreground group-disabled:opacity-40 ${today ? "font-semibold text-primary" : outside ? "text-foreground" : "font-medium text-foreground"}`}
      >
        {String(value)}
      </Text>
    </View>
  );
}
