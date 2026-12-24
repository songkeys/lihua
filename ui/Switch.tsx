import { Switch as Base } from "nsh/base";

export function Switch(props: {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
}) {
  return (
    <Base
      accessibilityLabel={props.label}
      checked={props.checked}
      disabled={props.disabled}
      onChange={(e) => props.onChange(e.checked)}
      class="disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-ring rounded-full"
      trackClass={`h-[22px] w-[36px] rounded-full p-0.5 transition-colors duration-180 ${props.checked ? "bg-primary" : "bg-selected"}`}
      thumbClass={`size-[18px] rounded-full shadow-sm transition-transform duration-180 ease-out ${props.checked ? "translate-x-[14px] bg-primary-foreground" : "bg-white"}`}
    />
  );
}
