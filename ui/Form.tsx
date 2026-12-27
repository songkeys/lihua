import type { JSX } from "nsh";
import { type InputRef, Text, View } from "nsh";
import { Input } from "nsh/base";

/** Settings that belong together, and what they have in common where that needs a word. */
export function Group(props: { title?: string; note?: string; children: JSX.Element }) {
  return (
    <View>
      <If when={props.title}>
        <Text role="header" accessibilityLevel={2} class="mb-1 text-lg/6 font-semibold text-foreground">
          {props.title}
        </Text>
      </If>
      <If when={props.note}>
        <Text class="mb-2 text-sm text-faint">{props.note}</Text>
      </If>
      <View>{props.children}</View>
    </View>
  );
}

/** One setting: what it is, and the control that changes it. Where there is no room for both, that is under it. */
export function Setting(props: {
  label: string;
  note?: string;
  /** The note says that something is wrong. */
  wrong?: boolean;
  lead?: JSX.Element;
  children?: JSX.Element;
}) {
  return (
    <View class="min-h-14 flex-row flex-wrap items-center gap-x-6 gap-y-3 border-t border-border py-3.5 first:border-t-0">
      <View class="min-w-0 shrink grow basis-44 flex-row items-center gap-3">
        {props.lead}
        <View class="min-w-0 flex-1 gap-0.5">
          <Text class="text-base text-foreground">{props.label}</Text>
          <If when={props.note}>
            <Text class={`text-sm ${props.wrong ? "text-foreground" : "text-faint"}`}>{props.note}</Text>
          </If>
        </View>
      </View>
      <View class="max-w-full shrink-0 flex-row items-center gap-2">{props.children}</View>
    </View>
  );
}

/** A field under its name, for forms. */
export const Labeled = (props: { label: string; children: JSX.Element }) => (
  <View>
    <Text class="mb-1.5 text-sm font-medium text-foreground">{props.label}</Text>
    {props.children}
  </View>
);

/** A line of text to fill in. */
export function Field(props: {
  ref?: (field: InputRef) => void;
  label: string;
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  multiline?: boolean;
  large?: boolean;
  autoFocus?: boolean;
  /** What is in it is picked when it gets the focus, for whoever wants something else there. */
  selected?: boolean;
  onSubmit?: () => void;
  onBlur?: () => void;
  class?: string;
}) {
  const size = () =>
    props.multiline ? "min-h-[72px] py-2 text-sm" : props.large ? "min-h-9 py-1.5 text-base" : "min-h-8 py-1.5 text-sm";
  return (
    <Input
      ref={props.ref}
      accessibilityLabel={props.label}
      value={props.value}
      onChange={(e) => props.onChange(e.value)}
      onSubmit={props.onSubmit && (() => props.onSubmit!())}
      // What comes of it may be that the user has to correct it, so the focus stays.
      submitBehavior={props.onSubmit && "submit"}
      onBlur={() => props.onBlur?.()}
      placeholder={props.placeholder}
      multiline={props.multiline}
      autoFocus={props.autoFocus}
      selectTextOnFocus={props.selected}
      autoCorrect={false}
      class={`rounded-[8px] border border-input bg-paper px-2.5 text-foreground placeholder:text-faint focus:ring-2 focus:ring-ring ${size()} ${props.class ?? ""}`}
    />
  );
}
