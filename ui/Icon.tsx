import { Image } from "nsh";
import { icons, type IconName } from "./icons";

/** An icon of the set, 16pt unless the class says otherwise. Color it with `tint-*`. */
export function Icon(props: { name: IconName; class?: string }) {
  return <Image src={icons[props.name]} class={`size-4 shrink-0 tint-muted-foreground ${props.class ?? ""}`} />;
}
