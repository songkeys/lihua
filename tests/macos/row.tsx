// A row by itself that two fingers push aside, for swipe.test.ts.
import { mount, Scroll, signal, Text, View } from "nsh";
import { type Act, Swipe } from "../../ui/Swipe";

const did = signal("nothing");
const act = (name: string, leaves = false): Act => ({
  icon: "check",
  name,
  tone: "done",
  leaves,
  run: () => did.set(name),
});

mount(() => (
  <View class="p-4">
    {/* A test lays its fingers only on what scrolls as it is, which a row at rest does not. The row is what lies under them. */}
    <Scroll horizontal testID="fingers" contentClass="w-full">
      <Swipe
        id="1"
        sides={{ right: { near: act("done", true), far: act("read") }, left: { far: act("deleted", true) } }}
      >
        <View role="button" accessibilityLabel="Letter" onPress={() => did.set("opened")} class="h-14" />
      </Swipe>
    </Scroll>
    <Text testID="did">{did()}</Text>
  </View>
));
