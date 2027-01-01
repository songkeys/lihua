import { cleanup, signal, Text, View, type ViewRef } from "nsh";
import { ShortcutInput } from "nsh/base";
import { type TranslationKey, t } from "nsh/i18n";
import { letterKeys, ownKeys, setLetterKeys, setOwnKeys, settles } from "../../src/prefs";
import { agents } from "../../src/mail";
import { assign, choosing, fixed, free, keysOf, type Shortcut, single, written } from "../../src/shortcuts";
import { aloud } from "../../src/text";
import { Button } from "../../ui/Button";
import { Group, Setting } from "../../ui/Form";
import { Icon } from "../../ui/Icon";
import { Key, keys } from "../../ui/Key";
import { Switch } from "../../ui/Switch";
import { toast } from "../../ui/Toast";
import { touch } from "../../ui/touch";

/** What one does, and the keys for it: those of a command can be changed, any others are what they are. */
type Entry = { does: TranslationKey; keys: Shortcut | string[] };

const groups = (): [TranslationKey, Entry[]][] => [
  [
    "shortcuts.read",
    [
      { does: "shortcuts.next", keys: ["down", "j"] },
      { does: "shortcuts.previous", keys: ["up", "k"] },
      { does: "shortcuts.on", keys: ["space"] },
      // The one that the pointer is on, or the first, at the end of its letter.
      { does: "shortcuts.look", keys: ["space"] },
      ...(touch ? [] : [{ does: "act.window", keys: "window" } as const]),
      { does: "print", keys: "print" },
      { does: "back", keys: ["escape"] },
    ],
  ],
  [
    "shortcuts.deal",
    [
      { does: "act.done", keys: "done" },
      { does: "act.later", keys: "later" },
      { does: "act.trash", keys: "trash" },
      { does: "undo", keys: "undo" },
      { does: "shortcuts.unread", keys: "read" },
      { does: "act.pin", keys: "pin" },
      { does: "act.folder", keys: "folder" },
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
      { does: "act.reply", keys: "reply" },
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

/** What a command is called here, if it is there. */
const nameOf = (what: Shortcut) => {
  const entry = groups()
    .flatMap(([, entries]) => entries)
    .find(({ keys }) => keys === what);
  return entry && t(entry.does);
};

export function Shortcuts() {
  const restore = () => {
    const own = ownKeys();
    setOwnKeys("{}");
    toast(t("shortcuts.restored"), { label: t("undo"), run: () => setOwnKeys(own) });
  };
  return (
    <>
      <Group>
        <Setting label={t("shortcuts.letters")} note={t("shortcuts.letters.note")}>
          <Switch label={t("shortcuts.letters")} checked={letterKeys()} onChange={setLetterKeys} />
        </Setting>
        <Setting label={t("shortcuts.own")} note={t(touch ? "shortcuts.own.note.touch" : "shortcuts.own.note")}>
          <Button label={t("shortcuts.restore")} disabled={ownKeys() === "{}"} onPress={restore} />
        </Setting>
      </Group>
      <Each of={groups()} key={([title]) => title}>
        {(group) => (
          <Group title={t(group()[0])}>
            <Each of={group()[1]} key={(entry) => entry.does}>
              {(entry) => <Line of={entry()} />}
            </Each>
          </Group>
        )}
      </Each>
    </>
  );
}

/** The keys that always work, and at the right those that go without ⌘, pale until they work too. */
function Line(props: { of: Entry }) {
  const own = () => (Array.isArray(props.of.keys) ? null : props.of.keys);
  const others = (at: 0 | 1) => {
    const all = Array.isArray(props.of.keys) ? props.of.keys : [fixed[props.of.keys]];
    return all.filter((key) => key !== undefined && Number(single(key)) === at) as string[];
  };
  const Kind = ({ at }: { at: 0 | 1 }) => (
    <>
      <If when={own()}>{(what) => <Place of={what()} at={at} name={t(props.of.does)} />}</If>
      <Each of={others(at)} key={(key) => key}>
        {(key, i) => (
          <>
            <If when={i() || (own() && keysOf(own()!)[at])}>
              <Text class="text-sm text-faint">{t("shortcuts.or")}</Text>
            </If>
            <View class="px-1">
              <Key shortcut={key()} />
            </View>
          </>
        )}
      </Each>
    </>
  );
  return (
    <View class="group min-h-11 flex-row items-center gap-x-2 border-t border-border py-1.5 first:border-t-0">
      <Text class="min-w-0 flex-1 text-base text-foreground">{t(props.of.does)}</Text>
      <View class="flex-row items-center gap-0.5">
        <Kind at={0} />
      </View>
      <View
        class={`-mr-1 w-[72px] flex-row items-center justify-end transition-opacity duration-180 ${letterKeys() ? "" : "opacity-40"}`}
      >
        <Kind at={1} />
      </View>
    </View>
  );
}

/** A key that can be changed. Pressed, it waits for another, and stays as wide as it is. */
function Place(props: { of: Shortcut; at: 0 | 1; name: string }) {
  let input!: ViewRef;
  const key = () => keysOf(props.of)[props.at];
  const waits = signal(false);
  let hide: (() => void) | undefined;
  const wait = (on: boolean) => {
    if (waits() === on) return;
    waits.set(on);
    choosing.set(on);
    if (!on) return hide?.();
    hide = toast(t("shortcuts.choose", { name: props.name, none: keys("backspace") }), undefined, 3_600_000);
  };
  // The window may be closed meanwhile.
  cleanup(() => wait(false));
  const take = (stroke: string) => {
    const next = stroke ? written(stroke) : null;
    if (next && !free(next)) return void toast(t("shortcuts.refused", { key: keys(next) }));
    const before = ownKeys();
    const loser = assign(props.of, props.at, next);
    const name = loser && nameOf(loser);
    input.blur();
    if (name) {
      toast(t("shortcuts.taken", { name, key: keys(next!) }), { label: t("undo"), run: () => setOwnKeys(before) });
    } else if (next && single(next) && !letterKeys()) {
      toast(t("keys.off"), { label: t("keys.on"), run: () => setLetterKeys(true) });
    }
  };
  return (
    <View
      class={`min-h-8 min-w-8 flex-row items-center justify-center rounded-[9px] px-1 transition-colors duration-120 ${waits() ? "bg-primary-soft ring-2 ring-primary" : "hover:bg-press"}`}
    >
      <If
        when={key()}
        else={<Icon name="plus" class={`size-3.5 tint-faint ${waits() ? "" : "opacity-0 group-hover:opacity-100"}`} />}
      >
        {(key) => <Key shortcut={key()} />}
      </If>
      <ShortcutInput
        ref={(view: ViewRef) => (input = view)}
        value=""
        accessibilityLabel={aloud(props.name, key() ? keys(key()!) : t("shortcuts.none"))}
        onChange={(e) => take(e.value)}
        onFocus={() => wait(true)}
        onBlur={() => wait(false)}
        class="absolute inset-0"
      />
    </View>
  );
}
