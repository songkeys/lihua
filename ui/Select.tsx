import { fontScale, platform, Text, View } from "nsh";
import { Select as Base } from "nsh/base";
import { focus } from "./focus";
import { Icon } from "./Icon";

/** A `note` says what it means, to whoever is about to choose. */
type Option<T extends string> = { value: T; title: string; note?: string; dot?: string };

/**
 * One of a few values, behind a button that shows the current one. It has room for the widest, so that nothing beside it
 * moves when another is chosen.
 */
export function Select<T extends string>(props: {
  label: string;
  value: T;
  options: Option<T>[];
  onChange: (value: T) => void;
  /** It lies on blue paper, among words. */
  blue?: boolean;
}) {
  const current = () => props.options.find((option) => option.value === props.value);
  /** A line of notes takes more room than the button has, so the list hangs from that and does not lie over it. */
  const noted = () => props.options.some(({ note }) => note);
  const dot = (color?: string) => (
    <If when={color}>
      <View class={`size-2 rounded-full ${color}`} />
    </If>
  );
  return (
    <Base
      accessibilityLabel={props.label}
      items={props.options.map(({ value, title }) => ({ value, title }))}
      value={props.value}
      onChange={(e) => e.value !== null && props.onChange(e.value as T)}
      align="end"
      offset={4}
      cover={noted() ? false : undefined}
      popupClass={popup}
      popupStyle={noted() ? { minWidth: 240 * fontScale() } : undefined}
      popupStartingClass="opacity-0 scale-[0.98]"
      popupEndingClass="opacity-0"
      popupMacos={{ backdrop: { material: "menu", blending: "behindWindow" } }}
      itemClass="min-h-8 flex-row items-center gap-2 rounded-[7px] px-2.5 py-1 text-sm text-popover-foreground focus:bg-selected"
      renderItem={(entry) => (
        <View class="flex-1 flex-row items-center gap-2">
          {dot(props.options[entry.index]?.dot)}
          <View class="flex-1">
            <Text class="text-sm text-popover-foreground">{entry.title}</Text>
            <If when={props.options[entry.index]?.note}>
              {(note) => <Text class="text-xs text-muted-foreground">{note()}</Text>}
            </If>
          </View>
          <If when={entry.value === props.value}>
            <Icon name="check" class="size-3.5 tint-foreground" />
          </If>
        </View>
      )}
      trigger={
        <View
          class={`min-h-8 max-w-full flex-row items-center gap-1.5 rounded-[8px] py-1 pr-1.5 pl-2.5 transition-colors duration-120 ${focus} ${props.blue ? "hover:bg-blue-line active:bg-blue-line" : "border border-input bg-paper hover:bg-hover active:bg-press"}`}
        >
          {dot(current()?.dot)}
          <View class="min-w-0 shrink">
            <Text class={`truncate text-sm ${props.blue ? "text-blue-ink" : "text-foreground"}`}>
              {current()?.title ?? ""}
            </Text>
            <If when={!props.blue}>
              <View class="h-0 overflow-hidden" accessibilityElementsHidden>
                <Each of={props.options}>{(option) => <Text class="text-sm">{option().title}</Text>}</Each>
              </View>
            </If>
          </View>
          <Icon name="chevron-down" class={`size-3.5 ${props.blue ? "tint-blue-ink/70" : "tint-faint"}`} />
        </View>
      }
    />
  );
}

/** Only a Mac blurs what lies behind a popup, so only there may it shine through. */
const paper = platform.os === "macos" ? "bg-popover" : "bg-popover-solid";

/** How every popup that hangs from a control looks. */
export const popup = `min-w-40 rounded-[11px] ${paper} p-1 shadow-xl ring-1 ring-border transition-[opacity,transform] duration-120 ease-out`;
