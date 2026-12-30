import { signal, View } from "nsh";
import { Window } from "nsh/desktop";
import { t } from "nsh/i18n";
import { Composer } from "../components/Composer";
import { LaterPanel } from "../components/LaterPanel";
import { Notices } from "../components/Notices";
import { paper } from "../components/Paper";
import type { Asking } from "../src/later";
import { close, inWindows, type Letter } from "../src/letters";
import { Toaster } from "../ui/Toast";

/** A window for every letter that somebody wants to have beside the others. */
export function LetterWindows() {
  return (
    <Each of={inWindows()}>
      {(letter) => (
        <Window
          id={letter().id}
          title={letter().subject() || t("compose")}
          titleBar={{ style: "hidden", height: 36 }}
          defaultSize={{ width: 660, height: 640 }}
          minSize={{ width: 520, height: 420 }}
          // One that cannot be kept comes back to the others.
          onOpenChange={(e) =>
            !e.open && inWindows().includes(letter()) && !close(letter()) && letter().place.set("desk")
          }
        >
          <Sheet letter={letter()} />
        </Window>
      )}
    </Each>
  );
}

function Sheet(props: { letter: Letter }) {
  const { letter } = props;
  const asking = signal<Asking | null>(null);
  return (
    <View class={`flex-1 ${paper.blue}`}>
      <View class="h-6 shrink-0" desktop={{ windowDrag: true }} />
      <Composer letter={letter} margin={40} asking={asking} />
      <LaterPanel asking={asking} />
      <Toaster onlyBad class="inset-x-0 bottom-20 px-6" />
      <Notices />
    </View>
  );
}
