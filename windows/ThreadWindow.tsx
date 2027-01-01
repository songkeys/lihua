import { untracked, View } from "nsh";
import { currentWindow, Window } from "nsh/desktop";
import { t } from "nsh/i18n";
import { Slip } from "../components/Answer";
import { Acts, One } from "../components/Bar";
import { FilesPanel } from "../components/FilesPanel";
import { FolderPanel } from "../components/FolderPanel";
import { Hold } from "../components/Hold";
import { LaterPanel } from "../components/LaterPanel";
import { Notices } from "../components/Notices";
import { letterOf } from "../components/pile";
import { Printer } from "../components/Printer";
import { Letter } from "../components/Reader";
import { Viewer } from "../components/Viewer";
import { MARGIN, TOP, WINDOW } from "../src/desk";
import { bindKeys } from "../src/keys";
import { closeApart, sheetOf } from "../src/letters";
import { apart, facing, Here, inHand, type Spot } from "../src/mail";
import { topBar } from "../src/windows";
import { PointerMenu } from "../ui/Menu";
import { Toaster } from "../ui/Toast";

const GAP = 12;
/** How far each lies from the one before it. */
const STEP = 26;

/** Where one opens until the user moves it: at the right of the main window, or over the letter there, beside the list. */
function beside(at: Spot) {
  const main = Window.get("main")?.state();
  if (!main?.display) return;
  const [{ origin, size }, area] = [main.bounds, main.display.visibleBounds];
  const step = STEP * apart().indexOf(at);
  return {
    x: Math.min(origin.x + size.width + GAP + step, area.origin.x + area.size.width - WINDOW.width),
    y: Math.max(area.origin.y, Math.min(origin.y + step, area.origin.y + area.size.height - WINDOW.height)),
  };
}

/** A window for every conversation that somebody wants to have beside the others. */
export function ThreadWindows() {
  return (
    <Each of={apart()}>
      {(at) => (
        <Window
          id={at().window}
          title={at().open()!.thread.subject || t("draft.untitled")}
          titleBar={topBar(15)}
          defaultSize={WINDOW}
          defaultPosition={untracked(() => beside(at()))}
          restoreBounds
          minSize={{ width: 540, height: 420 }}
          onOpenChange={(e) => !e.open && apart().includes(at()) && closeApart(at())}
        >
          <Here.Provider value={untracked(at)}>
            <Desk />
          </Here.Provider>
        </Window>
      )}
    </Each>
  );
}

/** The letter and the sheet it is answered on, as they lie in the main window, with what can be done over them. */
function Desk() {
  const at = Here();
  const window = currentWindow();
  bindKeys(at);
  const letter = () => letterOf(at, at.open()!);
  const sheet = () => ({ ...letter(), key: sheetOf(at.open()!.thread.id), blue: true });
  return (
    <View class="flex-1 bg-desk">
      <View
        class="flex-row items-center gap-2"
        style={{
          height: TOP,
          paddingLeft: Math.max(MARGIN, window.titleBar().left + 6),
          paddingRight: Math.max(MARGIN, window.titleBar().right),
        }}
        desktop={{ windowDrag: true }}
      >
        <Acts them={inHand(at)} />
        <One />
      </View>
      <Letter one={letter()} />
      <Slip one={sheet()} />
      <LaterPanel />
      <FolderPanel />
      <FilesPanel />
      <PointerMenu over={at.window} />
      <Viewer />
      <Printer />
      <Hold />
      <If when={facing() === at}>
        <Toaster class="inset-x-0 bottom-4 px-6" />
      </If>
      <Notices />
    </View>
  );
}
