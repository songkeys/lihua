import { View } from "nsh";
import { NavStack } from "nsh/base";
import { FilesPanel } from "../components/FilesPanel";
import { FolderPanel } from "../components/FolderPanel";
import { Hold } from "../components/Hold";
import { LaterPanel } from "../components/LaterPanel";
import { Notices } from "../components/Notices";
import { SlipsHere } from "../components/Slips";
import { Viewer } from "../components/Viewer";
import { desk } from "../src/desk";
import { looking } from "../src/pictures";
import { PointerMenu } from "../ui/Menu";
import { Toaster } from "../ui/Toast";
import { Dock } from "./Dock";
import { LetterPage } from "./LetterPage";
import { ListPage } from "./ListPage";
import { follow, nav } from "./nav";
import { Writing } from "./Writing";

/** All of the app where there is only room for one thing at a time. */
export function Phone() {
  follow();
  const foot = () => ({ left: desk().room.left, width: desk().room.width, bottom: desk().foot });
  return (
    <View class="flex-1">
      <NavStack state={nav} class="flex-1">
        {(route) => (route === "list" ? <ListPage /> : <LetterPage />)}
      </NavStack>
      <Dock />
      <Writing />
      <LaterPanel />
      <FolderPanel />
      <FilesPanel />
      <PointerMenu />
      <Viewer />
      <Hold />
      <Notices />
      {/* What goes wrong with a picture is said over it. */}
      <If when={!looking()}>
        <Toaster style={foot()} />
      </If>
      <SlipsHere style={foot()} />
    </View>
  );
}
