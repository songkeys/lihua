import { colorScheme, computed, createAnimatedValue, Image, View } from "nsh";
import { chinese, two } from "../src/text";
import { strike } from "./motion";
import { engraving } from "./stamps";


/** What a post office leaves on a letter: its scenic date stamp, here with the cat, and the place the letter is in now. */
function mark(at: number, ink: string) {
  const day = new Date(at);
  const date = [day.getFullYear(), two(day.getMonth() + 1), two(day.getDate())].join(".");
  const zh = chinese();
  return `<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 100 100" color="${ink}">
<defs><path id="low" d="M12.5 50a37.5 37.5 0 0 0 75 0"/></defs>
<circle cx="50" cy="50" r="47.5" fill="none" stroke="${ink}" stroke-width="2"/>
${engraving}
<g fill="${ink}" text-anchor="middle">
<text x="50" y="58.5" font-size="16" font-family="DIN Condensed, Helvetica Neue, sans-serif" font-weight="700" letter-spacing="1.1">${date}</text>
<text font-size="${zh ? 12 : 11}" letter-spacing="${zh ? 5 : 3}" font-family="${zh ? "PingFang SC" : "DIN Condensed"}, sans-serif" font-weight="600"><textPath href="#low" startOffset="50%">${zh ? "已处理" : "DONE"}</textPath></text>
</g></svg>`;
}

/** The mark of a letter that is dealt with. On a stamp its ink is always dark, on paper as that needs it. */
export function Postmark(props: { at: number; fresh?: boolean; onStamp?: boolean; class?: string }) {
  const ink = () => (colorScheme() === "dark" && !props.onStamp ? "#dbe8f7" : "#16294a");
  const print = computed(() => `data:image/svg+xml,${encodeURIComponent(mark(props.at, ink()))}`);
  /** A fresh one is seen coming down. */
  const down = createAnimatedValue(props.fresh ? 0 : 1);
  if (props.fresh) void strike(down, props.onStamp);
  const by = (from: number, to: number) => down.interpolate({ inputRange: [0, 1], outputRange: [from, to] });
  return (
    <View
      class={`pointer-events-none aspect-square ${props.class ?? ""}`}
      style={{ opacity: by(0.45, 0.88), transform: [{ scale: by(1.5, 1) }, { rotateZ: -14 }] }}
      accessibilityElementsHidden
    >
      <Image src={print()} class="absolute inset-0" />
    </View>
  );
}
