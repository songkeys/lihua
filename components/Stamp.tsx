import { Image, Text, View } from "nsh";
import cancel from "../assets/cancel.svg";
import paper from "../assets/stamp.svg";
import { initial } from "../src/text";

const INKS = 8;

/** The same person is always printed in the same ink. */
function ink(who: string) {
  let hash = 7;
  for (const char of who.toLowerCase()) hash = (hash * 31 + char.codePointAt(0)!) >>> 0;
  return (hash % INKS) + 1;
}

/** A person's stamp: people write letters, so letters carry one. Dealt with, it is cancelled. */
export function Stamp(props: { name: string; address: string; cancelled?: boolean; class?: string }) {
  const color = () => ink(props.address || props.name);
  return (
    <View class={`h-10 w-8 shrink-0 ${props.class ?? ""}`} accessibilityElementsHidden>
      <Image src={paper} class={`absolute inset-0 opacity-20 tint-stamp-${color()}`} />
      <View class={`absolute inset-[3.5px] rounded-[1.5px] border border-stamp-${color()}/25 bg-stamp-${color()}/10`} />
      <View class="absolute inset-0 items-center justify-center">
        <Text class={`font-letter text-[17px]/[22px] font-medium text-stamp-${color()}`}>{initial(props.name)}</Text>
      </View>
      <If when={props.cancelled}>
        <Image src={cancel} class="absolute inset-0 opacity-45 tint-foreground" />
      </If>
    </View>
  );
}

/** A machine's mark: printed postage, no stamp. */
export function Mark(props: { name: string; class?: string }) {
  return (
    <View
      class={`size-6 shrink-0 items-center justify-center rounded-full border border-input bg-card ${props.class ?? ""}`}
      accessibilityElementsHidden
    >
      <Text class="text-[11px]/[14px] font-semibold text-muted-foreground">{initial(props.name)}</Text>
    </View>
  );
}
