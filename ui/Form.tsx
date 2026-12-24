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

/** A field under its name, for forms. */
export function Labeled(props: { label: string; note?: string; children: JSX.Element }) {
  return (
    <View>
      <View class="mb-1.5 flex-row items-center gap-2">
        <Text class="flex-1 text-sm font-medium text-foreground">{props.label}</Text>
        <Text class="text-xs text-faint">{props.note ?? ""}</Text>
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
  large?: boolean;
  disabled?: boolean;
  readonly?: boolean;
  autoFocus?: boolean;
  onSubmit?: () => void;
  onBlur?: () => void;
  class?: string;
}) {
  const size = () => (props.multiline ? "min-h-16 py-1.5 text-sm" : props.large ? "h-9 text-[14px]" : "h-7 text-sm");
  return (
    <Input
      accessibilityLabel={props.label}
      value={props.value}
      onChange={(e) => props.onChange(e.value)}
      onSubmit={props.onSubmit && (() => props.onSubmit!())}
      // What comes of it may be that the user has to correct it, so the focus stays.
      submitBehavior={props.onSubmit && "submit"}
      onBlur={() => props.onBlur?.()}
      placeholder={props.placeholder}
      masked={props.masked}
      multiline={props.multiline}
      disabled={props.disabled}
      readonly={props.readonly}
      autoFocus={props.autoFocus}
      autoCorrect={false}
      class={`rounded-[8px] border border-input bg-card px-2.5 text-foreground placeholder:text-faint focus:ring-2 focus:ring-ring disabled:opacity-60 ${size()} ${props.class ?? ""}`}
    />
  );
}
