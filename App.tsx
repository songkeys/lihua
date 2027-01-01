import { computed, createMotion, mount, platform, untracked, View } from "nsh";
import { Application, Window } from "nsh/desktop";
import { Fresh } from "./components/Answer";
import { Bar } from "./components/Bar";
import { Cat } from "./components/Cat";
import { Daylight } from "./components/Daylight";
import { FilesPanel } from "./components/FilesPanel";
import { FolderPanel } from "./components/FolderPanel";
import { Headline, nothing } from "./components/Headline";
import { Hold } from "./components/Hold";
import { LaterPanel } from "./components/LaterPanel";
import { ListHead } from "./components/ListHead";
import { Log } from "./components/Log";
import { laid } from "./components/motion";
import { Notices } from "./components/Notices";
import { Awake } from "./components/Original";
import { Palette } from "./components/Palette";
import { Picked } from "./components/Picked";
import { tall } from "./components/pile";
import { Printer, PrintWindow } from "./components/Printer";
import { Rail } from "./components/Rail";
import { Flying, lit, Reader } from "./components/Reader";
import { SigningIn } from "./components/SignIn";
import { SlipsHere } from "./components/Slips";
import { ThreadList } from "./components/ThreadList";
import { Viewer } from "./components/Viewer";
import { greeted, Welcome } from "./components/Welcome";
import { Docks } from "./phone/Dock";
import { Hello, SignInSheet } from "./phone/Hello";
import { Pane } from "./phone/ListPage";
import { Phone } from "./phone/Phone";
import { Settings } from "./phone/Settings";
import { alerts } from "./src/alerts";
import { followAssistants } from "./src/assistants";
import { desk, small } from "./src/desk";
import { bindBack, bindKeys } from "./src/keys";
import { followCounting } from "./src/counting";
import { alone, followDrafts, onDesk } from "./src/letters";
import { followLinks } from "./src/links";
import { facing, greeting, MAIN, mailbox, page, picks, query, start } from "./src/mail";
import { menuBar } from "./src/menus";
import { loadPrefs } from "./src/prefs";
import { answer, SHEET, sheet, signingIn } from "./src/signin";
import { quit, tray } from "./src/tray";
import { keepUp } from "./src/updates";
import { inSettings, mainOpen, showMain, topBar } from "./src/windows";
import { PointerMenu } from "./ui/Menu";
import { Toaster } from "./ui/Toast";
import { touch } from "./ui/touch";
import { Float } from "./windows/Float";
import { LetterWindows } from "./windows/LetterWindow";
import { SettingsCard, SettingsWindow } from "./windows/SettingsWindow";
import { ThreadWindows } from "./windows/ThreadWindow";

/** Whether it is letters that lie on the desk, and not the list of what the assistants did. */
const onStage = () => page() !== "activity" || query() !== null;

/** The letter that greets is there until there is a mailbox, and it or the sheet that answers it has flown there. */
const greets = computed(() => !mailbox() || answer() !== null || greeting() || greeted());

/**
 * The cat has the desk beside the list to itself, or lies under the letter there and looks out as far as that leaves it:
 * with its tail at least, or not at all.
 */
function Asleep() {
  /** Where the letter ends that lies on it. */
  const under = () => desk().top + tall();
  const busy = () => onDesk() !== null || signingIn() !== null || picks().length > 0 || greeting();
  return (
    <Cat
      at={{ x: desk().nap, y: desk().rest }}
      size={desk().cat}
      seen={!busy() && onStage() && under() < desk().rest + 0.38 * desk().cat}
      // Its body reaches a quarter of its size down from the middle of it.
      whole={under() < desk().rest + desk().cat / 4}
    />
  );
}

/** What there is once there is a mailbox. */
function Desk() {
  const { opacity } = createMotion({ enter: "fadeIn", duration: 320 });
  /** The first letters of all are put on the desk under the one that greets. */
  const first = laid(untracked(greets) ? untracked(desk).room.height : 0);
  return (
    // A plain view around it all: paper unfolds from one place to another only inside one that holds both.
    <View class="absolute inset-0">
      <Asleep />
      <View class="pointer-events-box-none absolute inset-0" style={{ opacity }}>
        <If when={!touch} else={<Pane />}>
          <Rail />
          <ListHead />
          <Bar />
          <If when={onStage()}>
            <ThreadList />
          </If>
        </If>
        <If when={onStage()}>
          <Headline />
        </If>
      </View>
      <If when={onStage()} else={!touch && <Log />}>
        <View class="pointer-events-box-none absolute inset-0" style={first}>
          <Reader />
        </View>
        <Picked />
        <Each of={alone()}>
          {(letter) => (
            <Flying id={letter().kept()?.id ?? ""} at={middle()}>
              <Fresh letter={letter()} />
            </Flying>
          )}
        </Each>
        <Each of={sheet() && !answer() ? [sheet()!] : []}>
          {(form) => (
            <Flying id={SHEET} at={middle()}>
              <SigningIn form={form()} />
            </Flying>
          )}
        </Each>
      </If>
      <If when={touch}>
        <Docks />
      </If>
    </View>
  );
}

/** The middle of what lies beside the list as high as the room is. */
const middle = () => ({ x: desk().middle, y: desk().top + desk().room.height / 2 });

function Main() {
  bindKeys();
  if (platform.os === "android") bindBack();
  return (
    // What the user picks out of a text has the color of the desk. On computers the system says how that looks.
    <View class={`flex-1 ${touch ? "selection:bg-primary" : ""}`}>
      <If when={small()} else={<Wide />}>
        <If when={mailbox()}>
          <Phone />
        </If>
        <If when={greets()}>
          <Hello />
        </If>
        <Settings />
        <SignInSheet />
      </If>
      {/* On computers a sheet of paper keeps its web view, but on Windows the first one takes long to start. */}
      <If when={(touch || platform.os === "windows") && mailbox()}>
        <Awake />
      </If>
    </View>
  );
}

/** Where there is room for the list and a letter beside it. */
function Wide() {
  const foot = () =>
    touch
      ? { left: 12, width: desk().list.width - 16, bottom: desk().list.foot }
      : { left: desk().list.left, width: desk().list.width - 8, bottom: 14 };
  return (
    <Daylight at={lit()} clear={mailbox() !== null && nothing() && !onDesk() && !signingIn()}>
      <If when={mailbox()}>
        <Desk />
      </If>
      <If when={greets()}>
        <Welcome />
      </If>
      <LaterPanel />
      <FolderPanel />
      <FilesPanel />
      <PointerMenu />
      <Viewer />
      <Printer />
      <Palette />
      <Hold />
      {/* At the foot of the list, where the eye and the pointer are, unless those are in another window that has one. */}
      <If when={!inSettings() && (facing() ?? MAIN) === MAIN}>
        <Toaster style={foot()} />
      </If>
      <SlipsHere style={foot()} />
      <Notices />
      <If when={touch}>
        <SettingsCard />
      </If>
    </Daylight>
  );
}

await loadPrefs();
start();

mount(() => {
  menuBar();
  alerts();
  tray();
  followDrafts();
  followCounting();
  followAssistants();
  followLinks();
  keepUp();
  return (
    <>
      <Window
        id="main"
        title="Lihua"
        open={mainOpen()}
        onOpenChange={(e) => mainOpen.set(e.open)}
        defaultSize={{ width: 1320, height: 840 }}
        minSize={{ width: 960, height: 600 }}
        titleBar={topBar(6)}
        restoreBounds
      >
        <Main />
      </Window>
      {/* Elsewhere there is one window, and what else is open lies in it. */}
      <If when={platform.desktop}>
        <ThreadWindows />
        <LetterWindows />
        <SettingsWindow />
        <PrintWindow />
        <Float />
      </If>
    </>
  );
});

Application.on("reopen", showMain);

// Shutting down or logging out waits for this too.
Application.setQuitRequestOptions({ system: true });
Application.on("quitRequest", quit);
