import { signal, untracked, View } from "nsh";
import { Window } from "nsh/desktop";
import { t } from "nsh/i18n";
import { Composer } from "../components/Composer";
import { LaterPanel } from "../components/LaterPanel";
import { Notices } from "../components/Notices";
import { paper } from "../components/Paper";
import { desk } from "../src/desk";
import type { Asking } from "../src/later";
import { close, inWindows, type Letter } from "../src/letters";
import { Toaster } from "../ui/Toast";

const SIZE = { width: 660, height: 640 };
const GAP = 12;
/** How far each lies from the one before it. */
const STEP = 26;

/**
 * Where one opens until the user moves it: at the right of the main window, or else over the list there, wherever it
 * leaves more of the open letter in sight.
 */
function beside(letter: Letter) {
  const main = Window.get("main")?.state();
  if (!main?.display) return;
  const [{ origin, size }, area] = [main.bounds, main.display.visibleBounds];
  const { room, top } = desk();
  const start = origin.x + room.left;
  const right = Math.min(origin.x + size.width + GAP, area.origin.x + area.size.width - SIZE.width);
  const left = Math.max(area.origin.x, start - GAP - SIZE.width);
  const covers = { right: start + room.width - right, left: left + SIZE.width - start };
  const step = STEP * inWindows().indexOf(letter);
  return {
    x: (covers.right <= Math.max(0, covers.left) ? right : left) + step,
    y: Math.max(area.origin.y, Math.min(origin.y + top, area.origin.y + area.size.height - SIZE.height)) + step,
  };
}

/** A window for every letter that somebody wants to have beside the others. */
export function LetterWindows() {
  return (
    <Each of={inWindows()}>
      {(letter) => (
        <Window
          id={letter().id}
          title={letter().subject() || t("compose")}
          titleBar={{ style: "hidden", height: 36 }}
          defaultSize={SIZE}
          defaultPosition={untracked(() => beside(letter()))}
          restoreBounds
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
