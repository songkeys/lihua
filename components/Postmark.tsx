import { Text, View } from "nsh";

/** What the post office leaves on a letter it is done with: a round, dated print, a little askew. */
export function Postmark(props: { at: number; label: string; ink?: string; class?: string }) {
  const at = () => new Date(props.at);
  const two = (n: number) => String(n).padStart(2, "0");
  const text = () => (props.ink ? `text-${props.ink}` : "text-done");
  const line = () => (props.ink ? `border-${props.ink}` : "border-done");
  return (
    <View
      class={`size-[72px] shrink-0 -rotate-12 items-center justify-center rounded-full border-[1.5px] opacity-60 ${line()} ${props.class ?? ""}`}
      accessibilityLabel={props.label}
    >
      <View class={`size-[62px] items-center justify-center rounded-full border ${line()}`}>
        <Text class={`text-[8px]/[10px] font-semibold tracking-[0.12em] ${text()}`}>LIHUA</Text>
        <Text class={`font-letter text-[12px]/[17px] font-semibold ${text()}`}>
          {`${two(at().getMonth() + 1)}.${two(at().getDate())}`}
        </Text>
        <Text class={`text-[8px]/[10px] font-semibold tracking-[0.12em] ${text()}`}>{props.label.toUpperCase()}</Text>
      </View>
    </View>
  );
}
