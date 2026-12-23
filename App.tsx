import { mount, View } from "nsh";
import { Application, Window } from "nsh/desktop";
import { ActivityDrawer } from "./components/ActivityDrawer";
import { LaterPanel } from "./components/LaterPanel";
import { Palette } from "./components/Palette";
import { Reader } from "./components/Reader";
import { Sidebar } from "./components/Sidebar";
import { ThreadList } from "./components/ThreadList";
import { bindKeys } from "./src/keys";
import { lookAround, mailbox, start } from "./src/mail";
import { menuBar } from "./src/menus";
import { loadPrefs } from "./src/prefs";
import { Toaster } from "./ui/Toast";
import { LetterWindows } from "./windows/LetterWindow";
import { SettingsWindow } from "./windows/SettingsWindow";

function Main() {
  bindKeys();
  menuBar();
  return (
    <View class="flex-1 flex-row bg-glass">
      <Sidebar />
      <View class="min-w-0 flex-1 py-2 pr-2">
        <View class="flex-1 flex-row overflow-hidden rounded-[14px] bg-background shadow-sm ring-1 ring-border">
          <ThreadList />
          <Reader />
          <ActivityDrawer />
        </View>
      </View>
      <LaterPanel />
      <Palette />
      <Toaster />
      <LetterWindows />
      <SettingsWindow />
    </View>
  );
}

await loadPrefs();
start();
if (!mailbox()) lookAround();

mount(() => (
  <Window
    id="main"
    title="Lihua"
    defaultSize={{ width: 1240, height: 800 }}
    minSize={{ width: 960, height: 600 }}
    titleBar={{ style: "hidden", height: 52, controlsOffset: { x: 20, y: 19 } }}
    backdrop="sidebar"
    restoreBounds
  >
    <Main />
  </Window>
));

Application.on("reopen", () => {});
