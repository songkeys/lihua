import { View } from "nsh";
import { type TranslationKey, t } from "nsh/i18n";
import { looks } from "../../components/pushes";
import { type Push, swipes } from "../../src/prefs";
import { Group, Setting } from "../../ui/Form";
import { Icon } from "../../ui/Icon";
import { Select } from "../../ui/Select";
import { goesFar } from "../../ui/Swipe";
import { touch } from "../../ui/touch";

const names: Record<Push, TranslationKey> = {
  done: "act.done",
  later: "act.later",
  read: "swipes.read",
  pin: "act.pin",
  folder: "act.folder",
  trash: "act.trash",
  spam: "act.spam",
  none: "swipes.none",
};

/** What fingers do to a letter in the list: two on a touchpad, or one on the letter itself. */
export function Swipes() {
  const note = goesFar ? "swipes.note" : "swipes.note.near";
  const ways = (Object.keys(swipes) as (keyof typeof swipes)[]).filter((way) => goesFar || !way.endsWith("far"));
  const pushes = Object.keys(names) as Push[];
  return (
    <Group note={t(touch ? "swipes.note.touch" : note)}>
      <Each of={ways}>
        {(way) => {
          const [push, set] = swipes[way()];
          return (
            <Setting label={t(`swipes.${way()}`)} lead={<Pushed way={way()} push={push()} />}>
              <Select<Push>
                label={t(`swipes.${way()}`)}
                value={push()}
                options={pushes.map((value) => ({ value, title: t(names[value]) }))}
                onChange={set}
              />
            </Setting>
          );
        }}
      </Each>
    </Group>
  );
}

/** A letter in the list that is pushed aside, in small, with what comes out beside it. */
function Pushed(props: { way: keyof typeof swipes; push: Push }) {
  const right = () => props.way.startsWith("right");
  const [near, far] = ["translate-x-[24px]", "translate-x-[46px]"];
  const look = () => (props.push === "none" ? null : looks[props.push]);
  const place = () => {
    if (!look()) return "";
    const to = props.way.endsWith("far") ? far : near;
    return right() ? to : `-${to}`;
  };
  return (
    <View
      class="mr-1 h-9 w-[84px] shrink-0 overflow-hidden rounded-[8px] ring-1 ring-input"
      accessibilityElementsHidden
    >
      <If when={look()}>
        {(look) => (
          <View
            class={`absolute inset-0 justify-center bg-${look()[1]} ${right() ? "items-start pl-[5px]" : "items-end pr-[5px]"}`}
          >
            <Icon name={look()[0]} class="size-3.5 tint-background" />
          </View>
        )}
      </If>
      <View
        class={`absolute inset-0 justify-center gap-[5px] rounded-[7px] bg-paper px-3 shadow-sm transition-transform duration-180 ease-out motion-reduce:transition-none ${place()}`}
      >
        <View class="h-[3px] w-7 rounded-full bg-foreground/45" />
        <View class="h-[3px] rounded-full bg-foreground/20" />
      </View>
    </View>
  );
}
