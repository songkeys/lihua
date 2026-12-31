import { computed, keyboardFrame, View } from "nsh";
import { Sheet } from "nsh/base";
import { t } from "nsh/i18n";
import { Choice, Written } from "../components/Answer";
import { Composer } from "../components/Composer";
import { Behind, paper } from "../components/Paper";
import { Flying } from "../components/Reader";
import { desk, sides } from "../src/desk";
import { close, foldUp, type Letter, onDesk, writing, written } from "../src/letters";
import { conversation, type Leaving, leaving, MAIN, pulled } from "../src/mail";
import type { Draft } from "../src/native";
import { Toaster } from "../ui/Toast";

/** What lies on the sheet: a letter that is written, or one that is read before it goes out, and then its way there. */
type On = { letter?: Letter; draft?: Draft; leaves?: Leaving };

const on = computed<On | null>(() => {
  const leaves = leaving().find((one) => one.paid && (one.letter || one.sheet));
  if (leaves) return { ...leaves, leaves };
  const letter = writing(MAIN);
  if (letter) return { letter };
  const thread = pulled() ? conversation()?.thread : undefined;
  const [draft] = thread ? written(thread.id) : [];
  return draft ? { draft } : null;
});

/** Blue paper that comes up from below to be written on. Pulled down it is put away, with all that is on it. */
export function Writing() {
  /** What is put away stays what it is until it is out of sight. What was sent has gone by itself. */
  const last = computed<On | null>((before) => on() ?? (before?.leaves ? null : (before ?? null)));
  const leaves = () => last()?.leaves;
  const waits = (letter: Letter) =>
    written(letter.threadId ?? "").some(({ id, state }) => state === "waiting" && id !== letter.kept()?.id);
  const putAway = () => (onDesk() ? close(onDesk()!) : foldUp(MAIN));
  return (
    <Sheet
      open={on() !== null}
      onOpenChange={(e) => void (!e.open && putAway())}
      closeOnSwipe
      detents={["large"]}
      backdropClass={`transition-colors duration-240 ${last() && !leaves() ? "bg-scrim" : "bg-transparent"}`}
      accessibilityLabel={t(last()?.letter?.kind() === "new" ? "compose.new" : "act.reply")}
    >
      <View class="flex-1">
        <Flying id={leaves()?.id ?? ""} at={{ x: desk().width / 2, y: desk().height / 2 }}>
          <View
            class={`flex-1 rounded-t-[22px] pb-[env(safe-area-inset-bottom)] shadow-2xl ${paper.blue} ${last() ? "" : "opacity-0"}`}
            style={sides()}
          >
            <Each of={last()?.letter ? [last()!.letter!] : []}>
              {(letter) => (
                <Composer
                  letter={letter()}
                  crown={letter().kind() === "reply" && waits(letter()) ? <Choice own /> : undefined}
                  onClose={putAway}
                  leaves={leaves()}
                />
              )}
            </Each>
            <If when={last()?.letter ? null : last()?.draft}>
              {(draft) => <Written draft={draft()} beside onClose={putAway} onHeight={() => {}} leaves={leaves()} />}
            </If>
            <If when={!leaves()}>
              <Behind class="bg-linear-to-r from-blue to-blue-low" />
            </If>
            {/* Above the tools, which stand on the keyboard while there is one. */}
            <Toaster onlyBad class="inset-x-2" style={{ bottom: Math.max(72, keyboardFrame().height + 60) }} />
          </View>
        </Flying>
      </View>
    </Sheet>
  );
}
