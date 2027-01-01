import { Image, linkedSignal, signal, Text, untracked, View } from "nsh";
import { command, RichImage, type RichNodeViewProps, setNodeAttribute, Slider } from "nsh/base";
import { t } from "nsh/i18n";
import { pathToFileURL } from "url";
import type { Letter } from "../src/letters";
import { type DraftFile, engine } from "../src/native";
import { named, naming } from "../src/placed";
import { Button, IconButton } from "../ui/Button";

/**
 * A picture in the text of a letter that goes out, as wide as that says and no wider than its lines are. Where there is
 * none to be had, it says what it is called.
 */
export function Placed(props: { file?: DraftFile; name: string; width?: number | null }) {
  const file = untracked(() => props.file);
  const own = signal(file?.picture ?? null);
  const from = signal<string | undefined>(undefined);
  const lost = signal(!file);
  const fetch = async (id: string) => {
    const address = pathToFileURL(await engine.file(id)).href;
    if (!own()) {
      const { width, height } = await Image.getSize(address);
      own.set([width, height]);
    }
    from.set(address);
  };
  if (file) fetch(file.id).catch(() => lost.set(true));
  return (
    <If when={!lost()} else={<Text class="text-sm text-blue-ink/85">{props.name}</Text>}>
      <If when={own()}>
        {(own) => (
          <View
            class="max-w-full overflow-hidden rounded-[8px]"
            style={{ width: props.width || own()[0], aspectRatio: own()[0] / own()[1] }}
          >
            <Image src={from()} accessibilityLabel={props.name} class="flex-1" />
          </View>
        )}
      </If>
    </If>
  );
}

/** How narrow one can be made: there has to be something left to press on. */
const LEAST = 24;

/** One that is written around. Once it is selected, a pull at its corner makes it wider or narrower. */
function Written(props: RichNodeViewProps) {
  const it = () => named(props.node.attrs.src);
  const first = () => it().file?.picture?.[0];
  /** How wide it is meanwhile. */
  const pulled = linkedSignal<number | null>(() => (it(), null));
  const width = () => pulled() ?? it().width ?? first();
  const lines = signal(0);
  return (
    <View class="items-start" onLayout={(e) => lines.set(e.bounds.size.width)}>
      <View class={`max-w-full rounded-[8px] ${props.selected ? "ring-2 ring-primary" : ""}`}>
        <Placed file={it().file} name={props.node.attrs.alt} width={width()} />
      </View>
      <If when={props.selected && first()}>
        {/* As long as its lines are wide and as high as its thumb, which is at the corner then. */}
        <Slider
          value={width()}
          min={LEAST}
          max={lines()}
          onChange={({ value }) => pulled.set(value as number)}
          onChangeEnd={({ value }) => props.updateAttributes({ src: naming(it().id, value as number) })}
          accessibilityLabel={t("picture.width")}
          class="pointer-events-box-none absolute right-0 -bottom-5"
          style={{ left: LEAST }}
          trackClass="h-10 pointer-events-box-none"
          thumbClass="size-10 cursor-nwse-resize"
          renderThumb={() => (
            <View class="size-full items-center justify-center">
              <View class="size-4 rounded-full border-2 border-blue bg-primary" />
            </View>
          )}
        />
      </If>
    </View>
  );
}

/** Pictures among the words that one writes. A web page that somebody copies has others, which are left out. */
export const Pictures = RichImage.extend({
  node: {
    group: "block",
    attrs: { src: {}, alt: { default: null }, title: { default: null } },
    parseDOM: [{ tag: "img[data-file]", getAttrs: { src: "data-file", alt: "alt" } }],
    toDOM: ["img", { "data-file": { attr: "src" }, alt: { attr: "alt" } }],
  },
  addNodeView: () => Written,
  addInputRules: () => [],
});

/** How wide one can be, next to how wide it is at first. */
const widths = { small: 1 / 3, medium: 2 / 3, large: 1 };

/** What can be done with the one that is selected, whose `lines` are so wide here. */
export function Resize(props: { letter: Letter; lines: number }) {
  const { editor, files } = props.letter;
  const revision = signal(editor.revision);
  editor.on("revision", (now) => revision.set(now.revision));
  const it = () => (revision(), named((editor.getAttributes("image") as { src?: string }).src ?? ""));
  const run = (what: Parameters<typeof editor.run>[0]) => {
    editor.run(what);
    editor.focus();
  };
  return (
    <>
      <If when={it().file?.picture}>
        {(first) => (
          <Each of={Object.entries(widths)} key={([name]) => name}>
            {(entry) => {
              // A phone has less room than most pictures take, and each of these has to look different there too.
              const width = () =>
                entry()[1] === 1 ? first()[0] : Math.round(Math.min(first()[0], props.lines) * entry()[1]);
              return (
                <Button
                  small
                  kind="quiet"
                  label={t(`picture.${entry()[0] as keyof typeof widths}`)}
                  onPress={() => run(setNodeAttribute(editor.selection.anchor!, "src", naming(it().id, width())))}
                  class={it().width === width() ? "bg-press" : ""}
                />
              );
            }}
          </Each>
        )}
      </If>
      <If when={it().file}>
        {(file) => (
          <IconButton
            icon="paperclip"
            label={t("picture.attach")}
            onPress={() => {
              // It is there already if it was attached before.
              files.set([...files().filter(({ id }) => id !== file().id), file()]);
              run(command("deleteSelection"));
            }}
          />
        )}
      </If>
      <IconButton
        icon="trash-2"
        label={t("picture.remove")}
        onPress={() => {
          // One that was attached before would be so again.
          files.set(files().filter(({ id }) => id !== it().id));
          run(command("deleteSelection"));
        }}
      />
    </>
  );
}
