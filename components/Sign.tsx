import { caught } from "../src/mail";
import type { Thread } from "../src/native";
import { face, human } from "../src/text";
import { Face } from "./Stamp";

/** Who a letter is from, small enough for a line about it. */
export const Sign = (props: { thread: Thread; size?: number }) => (
  <Face
    of={props.thread.address}
    name={face(props.thread)}
    machine={!human(props.thread.kind)}
    doubtful={caught(props.thread)}
    size={props.size ?? 28}
  />
);
