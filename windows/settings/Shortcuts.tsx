import { Text, View } from "nsh";
import { type TranslationKey, t } from "nsh/i18n";
import { letterKeys, setLetterKeys, settles } from "../../src/prefs";
import { agents, folders } from "../../src/mail";
import { type Shortcut, shortcuts } from "../../src/shortcuts";
import { Group, Setting } from "../../ui/Form";
import { Key } from "../../ui/Key";
import { Switch } from "../../ui/Switch";

/** What one does, the keys for it, and the way to do it on a touchpad. */
type Entry = { does: TranslationKey; keys: Shortcut | string[]; gesture?: TranslationKey };

const groups = (): [TranslationKey, Entry[]][] => [
  [
    "shortcuts.read",
    [
      { does: "shortcuts.next", keys: ["down", "j"] },
      { does: "shortcuts.previous", keys: ["up", "k"] },
      { does: "shortcuts.on", keys: ["space"] },
      { does: "back", keys: ["escape"] },
    ],
  ],
  [
    "shortcuts.deal",
    [
      { does: "act.done", keys: "done", gesture: "shortcuts.right" },
      { does: "act.later", keys: "later" },
      { does: "act.trash", keys: "trash", gesture: "shortcuts.left.far" },
      { does: "undo", keys: "undo" },
      { does: "shortcuts.unread", keys: "read", gesture: "shortcuts.right.far" },
      { does: "act.pin", keys: "pin", gesture: "shortcuts.left" },
      ...(folders().length ? [{ does: "act.folder", keys: "folder" } as const] : []),
      { does: "shortcuts.welcome", keys: "welcome" },
      { does: "shortcuts.block", keys: "block" },
      { does: "shortcuts.several", keys: ["shift+down", "shift+j"] },
      { does: "shortcuts.all", keys: ["mod+a"] },
    ],
  ],
  [
    "shortcuts.write",
    [
      { does: "compose", keys: "compose" },
      // Return writes back to the letter that is open.
      { does: "act.reply", keys: ["enter", ...shortcuts.reply] },
      { does: "shortcuts.replyAll", keys: "replyAll" },
      { does: "act.forward.word", keys: "forward" },
      { does: "compose.send", keys: ["mod+enter"] },
      // With Shift it is the other of the two.
      { does: settles() ? "shortcuts.sendOnly" : "shortcuts.sendDone", keys: ["mod+shift+enter"] },
    ],
  ],
  [
    "shortcuts.go",
    [
      { does: "search", keys: "search" },
      { does: "shortcuts.palette", keys: "palette" },
      { does: "page.inbox", keys: "inbox" },
      { does: "page.later", keys: "laterPage" },
      { does: "page.done", keys: "donePage" },
      { does: "page.pinned", keys: "pinsPage" },
      { does: "page.sent", keys: "sentPage" },
      { does: "page.drafts", keys: "draftsPage" },
      { does: "page.trash", keys: "trashPage" },
      { does: "page.spam", keys: "spamPage" },
      ...(agents().length ? [{ does: "page.activity", keys: "activity" } as const] : []),
      { does: "settings", keys: "settings" },
    ],
  ],
  [
    "shortcuts.other",
    [
      { does: "fetch", keys: "fetch" },
      { does: "shortcuts.larger", keys: ["mod+plus"] },
      { does: "shortcuts.smaller", keys: ["mod+minus"] },
    ],
  ],
];

/** Those that work now: plain letters only do for whoever switched them on. */
function working({ keys }: Entry) {
  const all: (string | null)[] = Array.isArray(keys) ? keys : shortcuts[keys];
  return all.filter((key) => key !== null && (letterKeys() || !/^(shift\+)?[a-z\d/]$/.test(key))) as string[];
}

export function Shortcuts() {
  return (
    <>
      <Group>
        <Setting label={t("shortcuts.letters")} note={t("shortcuts.letters.note")}>
          <Switch label={t("shortcuts.letters")} checked={letterKeys()} onChange={setLetterKeys} />
        </Setting>
      </Group>
      <Each of={groups()} key={([title]) => title}>
        {(group) => (
          <Group title={t(group()[0])}>
            <Each of={group()[1].filter((entry) => working(entry).length)} key={(entry) => entry.does}>
              {(entry) => <Line of={entry()} />}
            </Each>
          </Group>
        )}
      </Each>
    </>
  );
}

function Line(props: { of: Entry }) {
  return (
    <View class="min-h-10 flex-row flex-wrap items-center gap-x-4 gap-y-1.5 border-t border-border py-2 first:border-t-0">
      <Text class="min-w-0 shrink grow basis-24 text-base text-foreground">{t(props.of.does)}</Text>
      <View class="ml-auto flex-row items-center gap-1.5">
        <If when={props.of.gesture}>
          <Text class="mr-2.5 text-sm text-faint">{t(props.of.gesture!)}</Text>
        </If>
        <Each of={working(props.of)} key={(key) => key}>
          {(key, at) => (
            <>
              <If when={at()}>
                <Text class="text-sm text-faint">{t("shortcuts.or")}</Text>
              </If>
              <Key shortcut={key()} />
            </>
          )}
        </Each>
      </View>
    </View>
  );
}
