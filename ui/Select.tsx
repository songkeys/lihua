import { Text, View } from "nsh";
import { Select as Base } from "nsh/base";
import { focus } from "./focus";
import { Icon } from "./Icon";

type Option<T extends string> = { value: T; title: string; dot?: string };

/** One of a few values, behind a button that shows the current one. */
export function Select<T extends string>(props: {
  label: string;
  value: T;
  options: Option<T>[];
  onChange: (value: T) => void;
  /** It lies on blue paper, among words. */
  blue?: boolean;
}) {
  const current = () => props.options.find((option) => option.value === props.value);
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
      popupClass={popup}
      popupStartingClass="opacity-0 scale-[0.98]"
      popupEndingClass="opacity-0"
      popupMacos={{ backdrop: { material: "menu", blending: "behindWindow" } }}
      itemClass="min-h-8 flex-row items-center gap-2 rounded-[7px] px-2.5 py-1 text-sm text-popover-foreground focus:bg-selected"
      renderItem={(entry) => (
        <View class="flex-1 flex-row items-center gap-2">
          {dot(props.options[entry.index]?.dot)}
          <Text class="flex-1 text-sm text-popover-foreground">{entry.title}</Text>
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
          <Text class={`shrink truncate text-sm ${props.blue ? "text-blue-ink" : "text-foreground"}`}>
            {current()?.title ?? ""}
          </Text>
          <Icon name="chevron-down" class={`size-3.5 ${props.blue ? "tint-blue-ink/70" : "tint-faint"}`} />
        </View>
      }
    />
  );
}

/** How every popup that hangs from a control looks. */
export const popup =
  "min-w-40 rounded-[11px] bg-popover p-1 shadow-xl ring-1 ring-border transition-[opacity,transform] duration-120 ease-out";
