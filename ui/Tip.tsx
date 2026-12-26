import { Text } from "nsh";
import { Tooltip } from "nsh/base";
import { keys } from "./Key";

/** What a control does and the keys that do it too. It is told below, for the words are above, or `beside` it. */
export function Tip(props: { label: string; shortcut?: string; beside?: boolean }) {
  return (
    <Tooltip
      placement={props.beside ? "right" : "bottom"}
      delay={500}
      offset={6}
      class="flex-row items-center gap-2 rounded-[7px] bg-popover-solid px-2 py-1 shadow-(color:--border) shadow-lg ring-1 ring-border transition-[opacity,transform] duration-120"
      startingClass="opacity-0 scale-[0.97]"
      endingClass="opacity-0"
    >
      <Text class="text-xs text-popover-foreground">{props.label}</Text>
      <If when={props.shortcut}>
        <Text class="text-xs text-faint">{keys(props.shortcut!)}</Text>
      </If>
    </Tooltip>
  );
}
