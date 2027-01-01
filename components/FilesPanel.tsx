import { computed, effect, fontScale, Image, keymap, platform, signal, Text, View } from "nsh";
import { Command } from "nsh/base";
import { t } from "nsh/i18n";
import { pathToFileURL } from "url";
import { small } from "../src/desk";
import { FILES, finding, type Finding, turnToLetter } from "../src/enclosures";
import { attachmentItems, openFile } from "../src/files";
import type { Enclosure } from "../src/native";
import { peek, shows, view } from "../src/peek";
import { isPicture } from "../src/pictures";
import { aloud, nameOf, size, spaced, when } from "../src/text";
import { sizeHere } from "../src/windows";
import { IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { asking, type Items, PointerMenu } from "../ui/Menu";
import { lit, Panel, panelField, panelRow, Title } from "../ui/Panel";
import { rowText, touch } from "../ui/touch";
import { icon, SaveAll } from "./Attachments";

/** Lists files with the letters they came with, next to what asked for them. */
export const FilesPanel = () => (
  <Panel asked={finding} width={400}>
    {(asked, close) => <Files of={asked} onClose={close} />}
  </Panel>
);

const ROW = touch ? 60 : 50;
/** With more than these it is quicker to type a name than to look for it. */
const MANY = 10;

function Files(props: { of: Finding; onClose: () => void }) {
  const { files, person, window } = props.of;
  const words = signal("");
  const room = sizeHere();
  const scale = () => Math.max(1, fontScale());
  const row = () => ROW * scale();
  /** As high as with all of them, so that nothing moves while one is looked for. What is around them needs the rest. */
  const height = () => Math.min(Math.min(files.length, 7.5) * row() + 8, room().height - 250 * scale());
  /** What tells one from others of its name: who sent it, or with what letter. */
  const about = ({ from, outgoing, subject }: Enclosure) =>
    [outgoing ? t("me") : !person && nameOf(from), person && subject].filter(Boolean).join(" · ");
  const aside = ({ date, size: bytes }: Enclosure) =>
    [when(date), !person && bytes && size(bytes)].filter(Boolean).join(" · ");
  const found = computed(() => {
    const wanted = words().trim().toLowerCase();
    return files.filter((file) => `${file.name}\n${about(file)}`.toLowerCase().includes(wanted));
  });
  const at = (id: string) => found().findIndex((file) => file.id === id);
  const these = (id: string) => ({ all: found(), at: at(id), window });
  const open = (id: string) => {
    const file = found()[at(id)];
    if (!isPicture(file)) return void openFile(file);
    props.onClose();
    void view(these(id));
  };
  const toLetter = (id: string) => {
    props.onClose();
    turnToLetter(found()[at(id)], window);
  };
  /** The row that the keys are on, or the pointer, as long as the keys are for the list. */
  const on = signal<string | null>(null);
  const keyed = signal(false);
  effect(() => {
    const id = on();
    if (!keyed() || !id) return;
    // Space looks into a file as it does under a letter, unless it is for the words. Of itself a list takes it for Return.
    const look = platform.os === "macos" && !words() && { space: () => void peek(these(id)) };
    return keymap.bind(
      { "mod+enter": () => toLetter(id), ...look },
      { when: "always", forFocus: true, overFocused: true },
    );
  });
  return (
    <View>
      <Title onClose={props.onClose}>
        {person ? spaced(t("files.with", { name: nameOf(person) })) : t("files.here")}
      </Title>
      <Command
        ref={(list) => !touch && queueMicrotask(() => list.focus())}
        items={found().map((file) => ({ id: file.id, label: aloud(file.name, about(file), aside(file)) }))}
        searchable={files.length > MANY}
        filterable={false}
        query={words()}
        onQueryChange={({ query }) => words.set(query)}
        placeholder={t("files.find")}
        accessibilityLabel={t("files.find")}
        onCancel={props.onClose}
        onHighlightChange={({ highlighted }) => on.set(highlighted)}
        onFocusIn={() => keyed.set(true)}
        onFocusOut={() => keyed.set(false)}
        onSelect={({ id }) => open(id)}
        {...panelField("mx-3 mt-1 mb-2")}
        listClass="px-2 pb-2"
        listStyle={{ height: found().length ? height() : 0 }}
        itemClass={`${panelRow} ${lit}`}
        empty={
          <Text class="-mt-2 px-5 pt-4 text-sm text-muted-foreground" style={{ height: height() }}>
            {t("files.none")}
          </Text>
        }
        renderItem={({ id }) => {
          const file = files.find((one) => one.id === id)!;
          const letter = { label: t("files.letter"), icon: "mail", shortcut: "mod+enter" } as const;
          const items = (): Items => [
            ...attachmentItems(file, () => void peek(these(id))),
            [{ ...letter, onSelect: () => toLetter(id) }],
          ];
          return (
            <View
              class="flex-row items-center gap-3"
              style={{ minHeight: row() }}
              {...asking(items, small() ? FILES : window)}
            >
              <If
                when={shows(file)}
                else={
                  <View class="size-9 items-center justify-center rounded-[8px] bg-hover">
                    <Icon name={icon(file)} />
                  </View>
                }
              >
                <Image
                  src={pathToFileURL(file.path!).href}
                  class="size-9 rounded-[8px] object-cover ring-1 ring-border"
                />
              </If>
              <View class="min-w-0 flex-1">
                <Text
                  class={`${rowText} font-medium text-foreground`}
                  style={{ numberOfLines: 1, textOverflow: "ellipsis-middle" }}
                >
                  {file.name}
                </Text>
                <View class="flex-row">
                  <Text class="min-w-0 shrink truncate text-small text-muted-foreground">{about(file)}</Text>
                  <Text class="text-small text-muted-foreground">{`${about(file) ? " · " : ""}${aside(file)}`}</Text>
                </View>
              </View>
              <IconButton {...letter} small={!touch} focusable={false} of={file.name} onPress={() => toLetter(id)} />
            </View>
          );
        }}
      />
      {/* What comes up from below lies over this only if it is in it. */}
      <If when={small()}>
        <PointerMenu over={FILES} />
      </If>
      <If when={!person && files.length > 1}>
        <View class="border-t border-border px-3 py-2">
          <SaveAll files={found()} />
        </View>
      </If>
    </View>
  );
}
