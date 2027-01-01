// The slips of what assistants are about to send, over all other apps, for the user to have them wherever they are.
import { untracked, View } from "nsh";
import { displays, Window } from "nsh/desktop";
import { t } from "nsh/i18n";
import { Slips, WIDE } from "../components/Slips";
import { cards } from "../src/counting";
import { FLOAT, floats } from "../src/windows";

/** The room around them for their shadow, and how much of that lies over the edge of the desktop. */
const AROUND = 40;
const OVER = 24;

/** In the corner at the right, over the Dock or the taskbar. At the top the system tells of things. */
function corner() {
  const { origin, size } = displays()[0].visibleBounds;
  const width = WIDE + 2 * AROUND;
  const height = Math.min(size.height, 760) + OVER;
  return {
    defaultSize: { width, height },
    defaultPosition: { x: origin.x + size.width + OVER - width, y: origin.y + size.height + OVER - height },
  };
}

export const Float = () => (
  <If when={floats && cards().length}>
    <Window id={FLOAT} kind="overlay" title={t("float")} pointerEvents="box-none" {...untracked(corner)}>
      <View class="pointer-events-box-none flex-1 items-end justify-end gap-2" style={{ padding: AROUND }}>
        <Slips width={392} />
      </View>
    </Window>
  </If>
);
