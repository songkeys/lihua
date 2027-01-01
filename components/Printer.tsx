// What prints a page on Windows and Linux. There only one that lies in a window can be printed.
import { effect, lifecycle, platform, signal, View, WebView } from "nsh";
import { currentWindow, focusedWindow, Window } from "nsh/desktop";
import { Here } from "../src/mail";
import { type Printed, printing } from "../src/print";

/** Has the page ask how it is to be printed, once it is all there. It does not wait long for pictures that are slow to come. */
const ASK = `(() => {
  let asked = false;
  const ask = () => {
    if (asked) return;
    asked = true;
    nsh.postMessage("asks");
    print();
  };
  addEventListener("load", ask);
  setTimeout(ask, 10000);
  addEventListener("afterprint", () => nsh.postMessage("printed"));
})()`;

/** Forgets one, wherever that had got to. */
function done(gone: Printed) {
  gone.asks();
  printing.set(printing().filter((one) => one !== gone));
}

const Page = (props: { it: Printed; onPrinted: () => void }) => (
  <WebView
    class="flex-1"
    html={props.it.page}
    injectedJavaScriptBeforeContentLoaded={ASK}
    incognito
    allowNavigation={[]}
    onMessage={({ data }) => (data === "asks" ? props.it.asks() : props.onPrinted())}
  />
);

/** Linux asks in a window of its own, over the one that the page is in. Nobody sees the page itself. */
export function Printer() {
  const at = Here();
  const here = () => (platform.os === "linux" ? printing().filter(({ window }) => window === at.window) : []);
  return (
    <Each of={here()} key={({ id }) => id}>
      {(it) => (
        <View class="pointer-events-none absolute size-px opacity-0" accessibilityElementsHidden>
          <Page it={it()} onPrinted={() => done(it())} />
        </View>
      )}
    </Each>
  );
}

/** Windows asks on the page, which is why that is in a window of its own. */
export const PrintWindow = () => (
  <Each of={platform.os === "windows" ? printing() : []} key={({ id }) => id}>
    {(it) => (
      <Window
        id={it().id}
        kind="dialog"
        parent={it().window}
        title={it().title}
        defaultSize={{ width: 1000, height: 760 }}
        onOpenChange={(e) => !e.open && done(it())}
      >
        <Asking it={it()} />
      </Window>
    )}
  </Each>
);

function Asking(props: { it: Printed }) {
  const here = currentWindow();
  const over = signal(false);
  // It has only begun to print by then, and stops if the page goes. So that stays for a while, out of sight.
  const printed = () => {
    here.hide();
    over.set(true);
    setTimeout(() => here.close(), 60_000);
  };
  // What tells of a file that was saved is a window of its own, as little seen as this one, and has the keys then. They go
  // back where they were, also after the system has asked for something more, unless the next page asks by now. That
  // window may take a moment to come, so it looks twice.
  effect(() => {
    if (!over() || lifecycle() !== "active" || printing().at(-1) !== props.it) return;
    const back = () => (focusedWindow()?.id ?? here.id) === here.id && here.parent?.focus();
    const looks = [300, 1500].map((after) => setTimeout(back, after));
    return () => looks.forEach((look) => clearTimeout(look));
  });
  return <Page it={props.it} onPrinted={printed} />;
}
