// The server of the user's mail calls an iPhone by way of Apple when there is something to tell. Lihua need not run for that:
// what shows the notification in its place is in `crates/lihua-notices`. Here Apple is asked to let the iPhone be called, and
// what the user presses there comes back.
import { computed, effect, platform } from "nsh";
import type { Press } from "./alerts";
import { following } from "./mail";
import { engine } from "./native";

export function onCalls(press: (one: Press) => void) {
  if (platform.os !== "ios") return;
  const push = import("nsh-extra").then(({ Push }) => {
    // Whoever is in Lihua hears of it there.
    Push.setForegroundPresentation({ banner: false, list: false, sound: false, badge: false });
    Push.on("token", ({ token }) => engine.registered(token));
    Push.on("press", ({ payload, action }) => {
      // It has no time if the server did not say what it was.
      const { id, at = 0 } = payload as { id: string; at?: number };
      press({ id, action, at });
    });
    return Push;
  });
  const linked = computed(() => !!following());
  effect(() => {
    // Without it the iPhone looks for mail by itself now and then.
    if (linked()) push.then((it) => it.register()).catch(() => {});
  });
}
