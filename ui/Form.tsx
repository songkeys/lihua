import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { Input } from "nsh/base";

/** Settings that belong together, on one card. */
export function Group(props: { title?: string; note?: string; children: JSX.Element }) {
  return (
    <View class="gap-2">
      <If when={props.title}>
        <Text class="px-1 text-sm font-medium text-foreground">{props.title}</Text>
      </If>
      <View class="rounded-[12px] border border-border bg-list px-4">{props.children}</View>
      <If when={props.note}>
        <Text class="px-1 text-xs text-faint">{props.note}</Text>
      </If>
    </View>
  );
}

/** One setting: what it is, and the control that changes it. */
export function Setting(props: { label: string; note?: string; lead?: JSX.Element; children?: JSX.Element }) {
  return (
    <View class="min-h-12 flex-row items-center gap-3 border-t border-border py-2.5 first:border-t-0">
      {props.lead}
      <View class="min-w-0 flex-1">
        <Text class="truncate text-sm text-foreground">{props.label}</Text>
        <If when={props.note}>
          <Text class="text-xs text-faint">{props.note}</Text>
        </If>
      </View>
      {props.children}
    </View>
  );
}

/** A line of text to fill in. */
export function Field(props: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  masked?: boolean;
  multiline?: boolean;
  autoFocus?: boolean;
  onSubmit?: () => void;
  class?: string;
}) {
  return (
    <Input
      accessibilityLabel={props.label}
      value={props.value}
      onChange={(e) => props.onChange(e.value)}
      onSubmit={props.onSubmit && (() => props.onSubmit!())}
      placeholder={props.placeholder}
      masked={props.masked}
      multiline={props.multiline}
      autoFocus={props.autoFocus}
      autoCorrect={false}
      class={`rounded-[8px] border border-input bg-card px-2.5 text-sm text-foreground placeholder:text-faint focus:ring-2 focus:ring-ring ${props.multiline ? "min-h-16 py-1.5" : "h-7"} ${props.class ?? ""}`}
    />
  );
}
