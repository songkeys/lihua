import { Text, View } from "nsh";
import { Select as Base } from "nsh/base";
import { Icon } from "./Icon";

export type Option<T extends string> = { value: T; title: string; dot?: string };

/** One of a few values, behind a button that shows the current one. */
export function Select<T extends string>(props: {
  label: string;
  value: T;
  options: Option<T>[];
  onChange: (value: T) => void;
  quiet?: boolean;
  disabled?: boolean;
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
      disabled={props.disabled}
      onChange={(e) => e.value !== null && props.onChange(e.value as T)}
      align="end"
      offset={4}
      popupClass={popup}
      popupStartingClass="opacity-0 scale-[0.98]"
      popupEndingClass="opacity-0"
      popupMacos={{ backdrop: { material: "menu", blending: "behindWindow" } }}
      itemClass="h-7 flex-row items-center gap-2 rounded-[6px] px-2 text-sm text-popover-foreground focus:bg-selected"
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
          class={`h-7 flex-row items-center gap-1.5 rounded-[8px] pr-1.5 pl-2.5 transition-colors duration-120 hover:bg-hover active:bg-press focus-visible:ring-2 focus-visible:ring-ring ${props.quiet ? "" : "border border-input bg-card"} ${props.disabled ? "opacity-40" : ""}`}
        >
          {dot(current()?.dot)}
          <Text class="text-sm text-foreground">{current()?.title ?? ""}</Text>
          <Icon name="chevron-down" class="size-3.5 tint-faint" />
        </View>
      }
    />
  );
}

/** How every popup that hangs from a control looks. */
export const popup =
  "min-w-40 rounded-[11px] bg-popover p-1 shadow-xl ring-1 ring-border transition-[opacity,transform] duration-120 ease-out";
