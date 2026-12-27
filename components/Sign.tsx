import { View } from "nsh";
import { caught } from "../src/mail";
import type { Thread } from "../src/native";
import { face, human } from "../src/text";
import { Mark, Stamp } from "./Stamp";

/** Who a letter is from, small enough for a line about it: a person's stamp, or a machine's mark. */
export function Sign(props: { thread: Thread }) {
  const thread = () => props.thread;
  return (
    <View class="w-7 items-center">
      <If
        when={human(thread().kind)}
        else={
          <Mark
            of={thread().address}
            name={face(thread())}
            doubtful={caught(thread())}
            class="size-7"
            textClass="text-xs"
          />
        }
      >
        <Stamp of={thread().address} name={face(thread())} doubtful={caught(thread())} class="w-7" />
      </If>
    </View>
  );
}
