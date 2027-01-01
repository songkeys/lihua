import type { JSX } from "nsh";
import { type InputRef, Text, View } from "nsh";
import { Input } from "nsh/base";
import { small } from "../src/desk";
import { keys, touch } from "./touch";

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
  /** What one writes there may be long, so on a phone it has a line of its own, from edge to edge. */
  wide?: boolean;
  children?: JSX.Element;
}) {
  return (
    <View class="min-h-14 flex-row flex-wrap items-center gap-x-6 gap-y-3 border-t border-border py-3.5 first:border-t-0">
      <View class={`min-w-0 shrink grow flex-row items-center gap-3 ${props.lead ? "basis-60" : "basis-44"}`}>
        {props.lead}
        <View class="min-w-0 flex-1 gap-0.5">
          <Text class="text-base text-foreground">{props.label}</Text>
          <If when={props.note}>
            <Text class={`text-sm ${props.wrong ? "text-foreground" : "text-faint"}`}>{props.note}</Text>
          </If>
        </View>
      </View>
      <View class={`${props.wide && small() ? "w-full" : "max-w-full"} shrink-0 flex-row flex-wrap items-center gap-2`}>
        {props.children}
      </View>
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
  takes?: keyof typeof keys;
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
  const size = () => {
    if (props.multiline) return touch ? "min-h-[92px] py-2.5 text-base" : "min-h-[72px] py-2 text-sm";
    if (touch) return "min-h-11 py-2 text-base";
    return props.large ? "min-h-9 py-1.5 text-base" : "min-h-8 py-1.5 text-sm";
  };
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
      {...(props.takes && keys[props.takes])}
      class={`${touch ? "rounded-[10px] px-3" : "rounded-[8px] px-2.5"} border border-input bg-paper text-foreground caret-primary placeholder:text-faint focus:ring-2 focus:ring-ring ${size()} ${props.class ?? ""}`}
    />
  );
}
