import { Switch as Base } from "nsh/base";
import { focus } from "./focus";

/** Off its track is empty, with a pale knob at the left; on it is filled. */
export function Switch(props: {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <Base
      accessibilityLabel={props.label}
      checked={props.checked}
      disabled={props.disabled}
      onChange={(e) => props.onChange(e.checked)}
      hitSlop={8}
      class={`rounded-full disabled:opacity-40 ${focus}`}
      trackClass="h-6 w-10 rounded-full border border-input bg-well p-[3px] transition-colors duration-160 checked:border-primary checked:bg-primary"
      thumbClass="size-4 rounded-full bg-white shadow-sm ring-1 ring-black/15 transition-[transform,background-color] duration-160 motion-reduce:transition-none checked:translate-x-4 checked:bg-primary-foreground checked:ring-0 dark:bg-muted-foreground"
    />
  );
}
