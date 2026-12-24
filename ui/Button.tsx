import type { JSX } from "nsh";
import { Text } from "nsh";
import { Button as Base } from "nsh/base";
import { Icon } from "./Icon";
import type { IconName } from "./icons";
import { keys } from "./Key";
import { Tip } from "./Tip";

type Kind = "primary" | "plain" | "quiet" | "danger";

const surface: Record<Kind, string> = {
  primary: "bg-primary hover:bg-primary/90 active:bg-primary/80",
  plain: "border border-input bg-card hover:bg-well active:bg-press",
  quiet: "hover:bg-hover active:bg-press aria-expanded:bg-press",
  danger: "border border-input bg-card hover:bg-destructive-soft active:bg-destructive-soft",
};
const label: Record<Kind, string> = {
  primary: "text-primary-foreground",
  plain: "text-foreground",
  quiet: "text-foreground",
  danger: "text-destructive",
};
const tint: Record<Kind, string> = {
  primary: "tint-primary-foreground",
  plain: "tint-muted-foreground",
  quiet: "tint-muted-foreground",
  danger: "tint-destructive",
};

const press =
  "transition-[background-color,transform,opacity] duration-120 active:scale-[0.98] disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-ring";

export function Button(props: {
  label: string;
  onPress?: () => void;
  kind?: Kind;
  icon?: IconName;
  iconClass?: string;
  /** Keys that do the same, written after the label. */
  shortcut?: string;
  small?: boolean;
  disabled?: boolean;
  busy?: boolean;
  class?: string;
}) {
  const kind = () => props.kind ?? "plain";
  return (
    <Base
      accessibilityLabel={props.label}
      disabled={props.disabled || props.busy}
      busy={props.busy}
      onPress={props.onPress}
      class={`shrink-0 flex-row items-center justify-center gap-1.5 rounded-[8px] ${props.small ? "h-6 px-2" : "h-7 px-3"} ${press} ${surface[kind()]} ${props.class ?? ""}`}
    >
      <If when={props.icon}>
        <Icon name={props.icon!} class={`-ml-0.5 size-[15px] ${props.iconClass ?? tint[kind()]}`} />
      </If>
      <Text class={`${props.small ? "text-xs" : "text-sm"} font-medium ${label[kind()]}`}>{props.label}</Text>
      <If when={props.shortcut}>
        <Text class={`text-xs ${label[kind()]} ${kind() === "primary" ? "opacity-75" : "opacity-55"}`}>
          {keys(props.shortcut!)}
        </Text>
      </If>
    </Base>
  );
}

/** A button that is only its icon; the label is its tooltip and its name. */
export function IconButton(props: {
  icon: IconName;
  label: string;
  shortcut?: string;
  onPress?: () => void;
  iconClass?: string;
  small?: boolean;
  primary?: boolean;
  disabled?: boolean;
  on?: boolean;
  class?: string;
  children?: JSX.Element;
}) {
  return (
    <Base
      accessibilityLabel={props.label}
      disabled={props.disabled}
      onPress={props.onPress}
      tooltip={<Tip label={props.label} shortcut={props.shortcut} />}
      class={`shrink-0 items-center justify-center rounded-[8px] ${props.small ? "size-6" : "size-7"} ${press} ${props.on ? "bg-press" : ""} ${surface[props.primary ? "primary" : "quiet"]} ${props.class ?? ""}`}
    >
      <Icon
        name={props.icon}
        class={`${props.small ? "size-3.5" : "size-4"} ${props.primary ? tint.primary : ""} ${props.iconClass ?? ""}`}
      />
    </Base>
  );
}
