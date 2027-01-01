// What goes out, as it will arrive.
import { linkedSignal, View } from "nsh";
import { TextView } from "nsh/base";
import { asides } from "../src/find";
import { type DraftFile, type Ending, engine } from "../src/native";
import { lettering } from "./MessageView";
import { Made } from "./Original";
import { Placed } from "./Placed";

/** The words of a letter, or those that stand under it. */
export const Outgoing = (props: { html: string; files: DraftFile[]; signature?: boolean; selectable?: boolean }) => (
  <TextView
    html={props.html}
    extensions={asides}
    classes={props.signature ? lettering.signature : lettering.mine}
    selectable={props.selectable}
    renderImage={({ src, alt, width }) => (
      <Placed file={props.files.find(({ id }) => src === `cid:${id}`)} name={alt ?? ""} width={Number(width) || null} />
    )}
  />
);

/** A signature under a letter. There is nothing to press in it. */
export const Signed = (props: { by: Ending & { id?: string } }) => (
  <View class="pointer-events-none">
    <If when={props.by.html} else={<Outgoing signature html={engine.signed(props.by)} files={props.by.files} />}>
      <Own id={props.by.id ?? ""} html={engine.signed(props.by)} />
    </If>
  </View>
);

/** How high each was when it was last seen, so that nothing moves when it is seen again. */
const heights = new Map<string, number>();

/** HTML of the user's own, on the white that it was made for. */
function Own(props: { id: string; html: string }) {
  const height = linkedSignal(() => heights.get(props.id) ?? 0);
  const told = (now: number) => {
    height.set(now);
    heights.set(props.id, now);
  };
  return (
    <View class="overflow-hidden rounded-[8px] bg-white px-3 py-2">
      {/* On Android nothing comes of a page that has no height at all. */}
      <View style={{ height: height() || 1 }}>
        <Made html={props.html} of="signature" onTell={(what) => "open" in what && told(what.height)} />
      </View>
    </View>
  );
}
