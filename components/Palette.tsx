import { batch, computed, fontScale, signal, Text, View, windowSize } from "nsh";
import { Command, Dialog } from "nsh/base";
import { t } from "nsh/i18n";
import { commands, names } from "../src/commands";
import { onDesk } from "../src/letters";
import { account, filters, inHand, reveal, search } from "../src/mail";
import { engine, type Thread } from "../src/native";
import { latest } from "../src/search";
import { goesBy, senders, when } from "../src/text";
import { paletteOpen } from "../src/windows";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { Key } from "../ui/Key";
import { oneLine } from "../ui/line";
import { Marked, read } from "./rows";
import { Sign } from "./Sign";

/** Everything the app can do and every letter in it, by typing. */
export function Palette() {
  const close = () => paletteOpen.set(false);
  return (
    <Dialog
      open={paletteOpen()}
      animation="fade"
      accessibilityLabel={t("palette")}
      onOpenChange={({ open }) => !open && close()}
      backdropClass="bg-scrim"
      class="mt-[92px] self-center overflow-hidden rounded-[18px] bg-popover-solid shadow-2xl ring-1 ring-border"
      style={{ width: 560 * Math.max(1, fontScale()) }}
    >
      <Commands onClose={close} />
    </Dialog>
  );
}

/** Something to do, or a letter that was found. */
type Line = {
  id: string;
  label: string;
  group: "letters" | "app" | "found";
  icon?: IconName;
  shortcut?: string;
  thread?: Thread;
  run: () => void;
};

function Commands(props: { onClose: () => void }) {
  // What there is to do, and to what, is as it was when the palette opened. A new letter hides the one that is open.
  const them = onDesk() ? [] : inHand();
  const all = commands(them);
  const text = signal("");
  const typed = () => text().trim();
  /** The letters most likely meant, and then the newest that say this. */
  const found = signal<Thread[]>([]);
  const look = latest(
    (text: string) => engine.seek({ text, account: null, deleted: false, limit: 20 }).catch(() => null),
    (results) => found.set([...(results?.best ?? []), ...(results?.threads ?? [])].slice(0, 6)),
  );
  const type = (value: string) => {
    text.set(value);
    void look(typed());
  };
  const lines = computed<Line[]>(() => {
    const named = typed()
      ? all.filter((one) => goesBy(names(one), typed().toLowerCase())).slice(0, 6)
      : all.filter((one) => !one.rare);
    const doings = named.map((command) => ({ ...command, group: command.about }));
    if (!typed()) return doings;
    const letters = found().map((thread): Line => ({
      id: thread.id,
      label: read(thread),
      group: "found",
      thread,
      run: () => reveal(thread.id, thread.found?.messageId),
    }));
    const everywhere = () =>
      batch(() => {
        account.set(null);
        filters.set([]);
        search(typed(), false);
      });
    return [
      ...doings,
      ...letters,
      {
        id: "everywhere",
        label: t("palette.search", { text: typed() }),
        group: "found",
        icon: "search",
        run: everywhere,
      },
    ];
  });
  return (
    <Command
      items={lines()}
      filterable={false}
      query={text()}
      onQueryChange={({ query }) => type(query)}
      placeholder={t("palette.placeholder")}
      accessibilityLabel={t("palette")}
      autoFocus
      onCancel={props.onClose}
      onSelect={({ id }) => {
        const line = lines().find((line) => line.id === id);
        props.onClose();
        line?.run();
      }}
      searchPrefix={<Sketch icon="search" class="size-[18px]" />}
      searchBarClass="flex-row items-center gap-3 border-b border-border px-5"
      searchClass="h-14 flex-1 text-lg text-foreground placeholder:text-muted-foreground"
      listClass="p-2"
      // What the window leaves under the field.
      listStyle={{ maxHeight: Math.min(460, windowSize().height - 92 - 57 - 32) }}
      separatorClass="h-1"
      itemClass="rounded-[10px] px-3 focus:bg-selected active:bg-press"
      renderGroup={({ heading }) => (
        <If
          when={heading === "letters"}
          else={
            <Text class="px-3 pt-2.5 pb-1 text-xs font-medium text-muted-foreground">
              {t(heading === "app" ? "palette.app" : "palette.letters")}
            </Text>
          }
        >
          <InHand them={them} />
        </If>
      )}
      renderItem={({ id }) => {
        // The same letter may be found by other words as one types on, and is drawn until it is gone.
        const line = computed<Line | undefined>((before) => lines().find((line) => line.id === id) ?? before);
        return (
          <If when={line()}>
            {(line) => (
              <If when={line().thread} else={<Doing line={line()} />}>
                {(thread) => <Found thread={thread()} typed={typed()} />}
              </If>
            )}
          </If>
        );
      }}
    />
  );
}

/** An icon in the place of a stamp, so that all words begin at one edge. */
const Sketch = (props: { icon: IconName; class?: string }) => (
  <View class="w-7 items-center">
    <Icon name={props.icon} class={props.class} />
  </View>
);

function Doing(props: { line: Line }) {
  return (
    <View class="min-h-10 flex-row items-center gap-3">
      <Sketch icon={props.line.icon!} />
      <Text class="min-w-0 flex-1 truncate text-sm text-foreground">{props.line.label}</Text>
      <If when={props.line.shortcut}>{(shortcut) => <Key shortcut={shortcut()} />}</If>
    </View>
  );
}

/** What the commands under it are about. */
function InHand(props: { them: Thread[] }) {
  const [thread, ...others] = props.them;
  return (
    <View class="min-h-11 flex-row items-center gap-3 px-3 pt-1">
      <If
        when={!others.length}
        else={<Text class="text-sm font-medium text-foreground">{t("several", { count: props.them.length })}</Text>}
      >
        <Sign thread={thread} />
        <Text class={`max-w-[50%] text-sm font-medium text-foreground ${oneLine}`}>{senders(thread)}</Text>
        <Text class={`min-w-0 flex-1 text-sm text-muted-foreground ${oneLine}`}>
          {thread.subject || t("draft.untitled")}
        </Text>
      </If>
    </View>
  );
}

/** A letter, and where in it stands what was typed. */
function Found(props: { thread: Thread; typed: string }) {
  const thread = () => props.thread;
  const name = () => cut(senders(thread()), props.typed);
  const subject = () => thread().found?.subject ?? [];
  const text = () => thread().found?.text ?? [];
  return (
    <View class="min-h-[54px] flex-row items-center gap-3 py-1.5">
      <Sign thread={thread()} />
      <View class="min-w-0 flex-1">
        <View class="flex-row items-center gap-3">
          <Text class={`max-w-[50%] text-sm font-medium text-foreground ${oneLine}`}>
            <Marked of={name()} />
          </Text>
          <Text class={`min-w-0 flex-1 text-sm text-foreground ${oneLine}`}>
            <Marked of={subject().length ? subject() : [thread().subject || t("draft.untitled")]} />
          </Text>
          <Text class="text-xs text-muted-foreground">{when(thread().date)}</Text>
        </View>
        <Text class={`text-sm text-muted-foreground ${oneLine}`}>
          <Marked of={text().length ? text() : [thread().snippet]} />
        </Text>
      </View>
    </View>
  );
}

/** Cuts words so that the second piece is what was looked for, the way the engine cuts a letter's. */
function cut(words: string, wanted: string) {
  const at = words.toLowerCase().indexOf(wanted.toLowerCase());
  return at < 0 ? [words] : [words.slice(0, at), words.slice(at, at + wanted.length), words.slice(at + wanted.length)];
}
