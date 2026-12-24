import { mount, View } from "nsh";
import { Application, Window } from "nsh/desktop";
import { LaterPanel } from "./components/LaterPanel";
import { Palette } from "./components/Palette";
import { Reader } from "./components/Reader";
import { Sidebar } from "./components/Sidebar";
import { ThreadList } from "./components/ThreadList";
import { Welcome } from "./components/Welcome";
import { alerts } from "./src/alerts";
import { bindKeys } from "./src/keys";
import { asking } from "./src/later";
import { leave } from "./src/letters";
import { mailbox, start } from "./src/mail";
import { menuBar } from "./src/menus";
import { loadPrefs } from "./src/prefs";
import { inSettings, mainOpen, showMain } from "./src/windows";
import { Toaster } from "./ui/Toast";
import { LetterWindows } from "./windows/LetterWindow";
import { SettingsWindow } from "./windows/SettingsWindow";
import { SignInWindow } from "./windows/SignInWindow";

function Main() {
  bindKeys();
  return (
    <View class="flex-1">
      <If when={mailbox()} else={<Welcome />}>
        <View class="flex-1 flex-row bg-glass">
          <Sidebar />
          <View class="min-w-0 flex-1 py-2 pr-2">
            <View class="flex-1 flex-row overflow-hidden rounded-[14px] bg-background shadow-sm ring-1 ring-border">
              <ThreadList />
              <Reader />
            </View>
          </View>
        </View>
      </If>
      <LaterPanel asking={asking} />
      <Palette />
      {/* Over the foot of the list, where nothing is written or read, and above what waits there. */}
      <If when={!inSettings()}>
        <Toaster class="bottom-[58px] left-[212px] w-[372px] px-3 pb-3" />
      </If>
    </View>
  );
}

await loadPrefs();
start();

mount(() => {
  menuBar();
  alerts();
  return (
    <>
      <Window
        id="main"
        title="Lihua"
        open={mainOpen()}
        onOpenChange={(e) => mainOpen.set(e.open)}
        onFocusChange={(e) => e.focused && inSettings.set(false)}
        defaultSize={{ width: 1240, height: 800 }}
        minSize={{ width: 960, height: 600 }}
        titleBar={{ style: "hidden", height: 52, controlsOffset: { x: 20, y: 19 } }}
        backdrop="sidebar"
        restoreBounds
      >
        <Main />
      </Window>
      <LetterWindows />
      <SettingsWindow />
      <SignInWindow />
    </>
  );
});

Application.on("reopen", showMain);

// Shutting down or logging out waits for this too.
Application.setQuitRequestOptions({ system: true });
Application.on("quitRequest", () => void leave().finally(() => Application.quit()));
