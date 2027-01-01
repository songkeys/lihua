import { fontScale, Text, type ViewRef } from "nsh";
import { Button as Base } from "nsh/base";
import { aloud } from "../src/text";
import { focus } from "./focus";
import { Icon } from "./Icon";
import type { IconName } from "./icons";
import { Tip } from "./Tip";
import { touch } from "./touch";

/** `glass` lies on the desk, `blue` and `clear` on blue paper, the others on white. */
type Kind = "primary" | "plain" | "glass" | "quiet" | "danger" | "blue" | "clear";

const surface: Record<Kind, string> = {
  primary: "bg-primary hover:bg-primary/90 active:bg-primary/80",
  plain: "border border-input hover:bg-hover active:bg-press",
  glass: "border border-glass-edge bg-glass shadow-xs ring-1 ring-border hover:bg-glass-press active:bg-glass-press",
  quiet: "hover:bg-hover active:bg-press",
  danger: "border border-input hover:bg-destructive-soft active:bg-destructive-soft",
  blue: "border border-blue-ink/30 hover:bg-blue-line active:bg-blue-line",
  clear: "hover:bg-blue-line active:bg-blue-line",
};
const ink: Record<Kind, [text: string, icon: string]> = {
  primary: ["text-primary-foreground", "tint-primary-foreground"],
  plain: ["text-foreground", "tint-foreground"],
  glass: ["text-foreground", "tint-foreground"],
  quiet: ["text-foreground", "tint-foreground"],
  danger: ["text-destructive", "tint-destructive"],
  blue: ["text-blue-ink", "tint-blue-ink"],
  clear: ["text-blue-ink", "tint-blue-ink"],
};

const press = `transition-[background-color,transform,opacity] duration-120 active:scale-[0.97] disabled:opacity-40 ${focus}`;

const sizes = {
  small: { box: "min-h-7 gap-1.5 px-3", text: "text-small", icon: "size-3.5 -ml-0.5" },
  usual: { box: "min-h-9 gap-2 px-4", text: "text-sm", icon: "size-4 -ml-0.5" },
  large: { box: "min-h-10 gap-2.5 px-5", text: "text-base", icon: "size-[18px] -ml-0.5" },
};

/** A finger is let miss it by a little, but not where another one may be beside it. */
const near = touch ? { top: 8, bottom: 8 } : undefined;

/** How narrow what holds the buttons has to be for some to do without their words: less so, the larger those are. */
const narrow = () => `@max-[${Math.round(420 * fontScale())}px]`;

export function Button(props: {
  ref?: (view: ViewRef) => void;
  label: string;
  /** What it belongs to, read out after the label where there are several of the same label. */
  of?: string;
  onPress?: () => void;
  kind?: Kind;
  icon?: IconName;
  iconClass?: string;
  /** Keys that do the same. The tooltip names them. */
  shortcut?: string;
  /** Leaves only the icon where its container has little room for all its buttons. */
  folds?: boolean;
  small?: boolean;
  large?: boolean;
  disabled?: boolean;
  /** What it switches is on. */
  on?: boolean;
  class?: string;
}) {
  const kind = () => props.kind ?? "plain";
  const size = () => sizes[props.small ? "small" : props.large ? "large" : "usual"];
  return (
    <Base
      ref={props.ref}
      accessibilityLabel={aloud(props.label, props.of)}
      disabled={props.disabled}
      selected={props.on}
      onPress={props.onPress}
      hitSlop={near}
      tooltip={props.folds || props.shortcut ? <Tip label={props.label} shortcut={props.shortcut} /> : undefined}
      class={`shrink-0 flex-row items-center justify-center rounded-full ${size().box} ${press} ${props.on ? "bg-press" : ""} ${surface[kind()]} ${props.folds ? `${narrow()}:px-2.5` : ""} ${props.class ?? ""}`}
    >
      <If when={props.icon}>
        <Icon name={props.icon!} class={`${size().icon} ${props.iconClass ?? ink[kind()][1]}`} />
      </If>
      {/* While the button glides to another width, another label comes as the old one goes, and is not cut off by it. */}
      <Each of={[props.label]}>
        {(label) => (
          <Text class={`font-medium ${size().text} ${ink[kind()][0]} ${props.folds ? `${narrow()}:hidden` : ""}`}>
            {label()}
          </Text>
        )}
      </Each>
    </Base>
  );
}

/** A button that is only its icon; the label is its tooltip and its name. */
export function IconButton(props: {
  ref?: (view: ViewRef) => void;
  icon: IconName;
  label: string;
  /** As for `Button`. */
  of?: string;
  shortcut?: string;
  onPress?: () => void;
  iconClass?: string;
  /** It lies on blue paper. */
  blue?: boolean;
  small?: boolean;
  disabled?: boolean;
  /** Whether Tab stops at it. It need not in a row of a list, where a key does the same. */
  focusable?: boolean;
  /** What it switches is on. */
  on?: boolean;
  class?: string;
}) {
  return (
    <Base
      ref={props.ref}
      accessibilityLabel={aloud(props.label, props.of)}
      disabled={props.disabled}
      focusable={props.focusable}
      selected={props.on}
      onPress={props.onPress}
      hitSlop={near}
      tooltip={<Tip label={props.label} shortcut={props.shortcut} />}
      class={`shrink-0 items-center justify-center rounded-full ${props.small ? "size-7" : "size-9"} ${press} ${props.on ? "bg-press" : ""} ${surface[props.blue ? "clear" : "quiet"]} ${props.class ?? ""}`}
    >
      <Icon
        name={props.icon}
        class={`${props.small ? "size-3.5" : "size-[17px]"} ${props.on ? "tint-primary" : (props.iconClass ?? (props.blue ? "tint-blue-ink" : ""))}`}
      />
    </Base>
  );
}
