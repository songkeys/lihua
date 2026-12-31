// A row by itself that two fingers push aside, for swipe.test.ts.
import { mount, platform, signal, Text, View } from "nsh";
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
    <Swipe id="1" sides={{ right: { near: act("done", true), far: act("read") }, left: { far: act("deleted", true) } }}>
      <View role="button" accessibilityLabel="Letter" onPress={() => did.set("opened")} class="h-14" />
    </Swipe>
    <Text testID="did">{did()}</Text>
    <Text testID="os">{platform.os}</Text>
  </View>
));
