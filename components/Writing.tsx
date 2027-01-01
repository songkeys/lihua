import { keymap, signal, View } from "nsh";
import {
  chain,
  command,
  extendMarkRange,
  Input,
  type RichCommand,
  RichEditor,
  type RichEditorSession,
  setTextSelection,
} from "nsh/base";
import { t } from "nsh/i18n";
import { attachDropped, attachPasted, insertPictures } from "../src/files";
import { follow, type Pad } from "../src/letters";
import { IconButton } from "../ui/Button";
import type { IconName } from "../ui/icons";
import { typing } from "../ui/typing";
import { typeset } from "./Paper";
import { Resize } from "./Placed";

/** What is being written, set the way it will arrive: a letter, or `small` print with its lines close together. */
export function Writing(props: { on: Pad; small?: boolean; autoFocus?: boolean; class?: string }) {
  const { editor, body } = props.on;
  const words = signal(false);
  const picture = signal(false);
  const size = signal({ width: 0 });
  /** Where the picture stands that is selected. */
  const box = () => (size(), picture() ? (editor.selectionRect() as { y: number; height: number } | null) : null);
  return (
    <View class={props.class}>
      <RichEditor
        editor={editor}
        autoFocus={props.autoFocus}
        autoCorrect
        autoCapitalize="sentences"
        accessibilityLabel={t("compose.body")}
        placeholder={t("compose.body")}
        {...typing}
        onChange={() => body.set(editor.getMarkdown().trimEnd())}
        onSelectionChange={({ selection: { kind, empty, from } }) => {
          picture.set(kind === "node" && editor.nodeAt(from)?.type === "image");
          words.set(!picture() && !empty);
        }}
        onContentSizeChange={({ contentSize }) => {
          size.set(contentSize);
          follow(editor);
        }}
        onPasteFiles={({ paste }) => {
          // Some programs put a picture of the text they copy next to it, and the Finder the name of a file.
          if (paste.text && !paste.uris.length) editor.pasteHTML(paste.html) || editor.pasteText(paste.text);
          else void attachPasted(props.on, paste);
        }}
        onFileDrop={(drop) => {
          const at = drop.pagePosition && editor.posAtPageCoords(drop.pagePosition);
          if (typeof at === "number") editor.run(setTextSelection(at));
          if (drop.links.length) editor.pasteText(drop.links.join("\n"));
          void attachDropped(props.on, drop, true);
        }}
        bubbleMenu={
          words() ? (
            <View class={over}>
              <Formats on={props.on} />
            </View>
          ) : undefined
        }
        // As it is set once it is written, to the line.
        class={`-m-2.5 ${props.small ? `${typeset.small} text-blue-ink/80` : `${typeset.letter} text-blue-ink`}`}
        classes={{
          // What is round a picture that is selected has room there.
          content: `p-2.5 ${props.small ? "" : "gap-[14px]"}`,
          placeholder: "text-blue-ink/75",
          caret: "bg-primary",
          dropCursor: "bg-primary",
          bulletMarker: "text-blue-ink/75",
          orderedMarker: "text-blue-ink/75",
          taskCheckbox: "size-4 rounded-[5px] border border-blue-ink/65 checked:border-primary checked:bg-primary",
          taskCheckmark: "text-[10px] text-primary-foreground",
          nodes: {
            "heading[level=1]": "text-2xl font-semibold",
            "heading[level=2]": "text-xl font-semibold",
            heading: "font-semibold",
            bulletList: "gap-1 pl-5",
            orderedList: "gap-1 pl-5",
            blockquote: "gap-2.5 border-l-2 border-blue-ink/30 pl-3.5 text-blue-ink/85",
            codeBlock: "rounded-[10px] bg-blue-line p-3 font-mono text-sm",
            horizontalRule: "my-1 h-px bg-blue-ink/30",
            tableHeader: "bg-blue-line px-3 py-2 text-sm font-semibold",
            tableCell: "px-3 py-2 text-sm",
          },
          marks: {
            bold: "font-semibold",
            link: "text-primary underline",
            code: "rounded-[4px] bg-blue-line font-mono text-sm",
          },
        }}
      />
      <If when={box()}>
        {(box) => (
          <View
            class="pointer-events-box-none absolute inset-x-0 items-start"
            style={{ top: box().y - 10, height: box().height }}
          >
            {/* Over the picture, and while that begins above what is in view, on it. */}
            <View class={`sticky top-3 -mt-[52px] ${over}`}>
              <Resize on={props.on} lines={size().width} />
            </View>
          </View>
        )}
      </If>
    </View>
  );
}

type Format = "bold" | "italic" | "strike" | "bulletList" | "orderedList" | "blockquote";

const formats: { name: Format; icon: IconName; run: RichCommand; shortcut: string }[] = [
  { name: "bold", icon: "bold", run: command("toggleBold"), shortcut: "mod+b" },
  { name: "italic", icon: "italic", run: command("toggleItalic"), shortcut: "mod+i" },
  { name: "strike", icon: "strikethrough", run: command("toggleStrike"), shortcut: "mod+shift+s" },
  { name: "bulletList", icon: "list", run: command("toggleBulletList"), shortcut: "mod+shift+8" },
  { name: "orderedList", icon: "list-ordered", run: command("toggleOrderedList"), shortcut: "mod+shift+7" },
  { name: "blockquote", icon: "text-quote", run: command("toggleBlockquote"), shortcut: "mod+shift+b" },
];

/** What lies over the words that it is for. */
const over = "flex-row items-center gap-0.5 rounded-[11px] bg-popover-solid p-1 shadow-lg ring-1 ring-border";

/** What can be done to the selected words: over them, or in a line of its own on the `blue` sheet, which has pictures as well. */
export function Formats(props: { on: Pad; blue?: boolean }) {
  const { editor } = props.on;
  const revision = signal(editor.revision);
  editor.on("revision", (now) => revision.set(now.revision));
  const active = (name: string) => (revision(), editor.isActive(name));
  const linking = signal(false);
  return (
    <View class="flex-row items-center gap-0.5">
      <If when={!linking()} else={<LinkField editor={editor} onClose={() => linking.set(false)} />}>
        <Each of={formats} key={(format) => format.name}>
          {(format) => (
            <IconButton
              blue={props.blue}
              icon={format().icon}
              label={t(`format.${format().name}`)}
              shortcut={format().shortcut}
              on={active(format().name)}
              onPress={() => {
                editor.run(format().run);
                editor.focus();
              }}
            />
          )}
        </Each>
        <IconButton
          blue={props.blue}
          icon="link"
          label={t("format.link")}
          on={active("link")}
          onPress={() => linking.set(true)}
        />
        <If when={props.blue}>
          <IconButton blue icon="image" label={t("format.picture")} onPress={() => void insertPictures(props.on)} />
        </If>
      </If>
    </View>
  );
}

/** Where the selected words lead. Left empty, nowhere. */
function LinkField(props: { editor: RichEditorSession; onClose: () => void }) {
  const { editor, onClose } = props;
  const { href } = editor.getAttributes("link") as { href?: string };
  const close = () => {
    onClose();
    editor.focus();
  };
  const link = (to: string) => {
    editor.run(chain([extendMarkRange("link"), to ? command("setLink", { href: whole(to) }) : command("unsetLink")]));
    close();
  };
  keymap.bind("escape", close, { when: "always", overFocused: true });
  return (
    <Input
      autoFocus
      defaultValue={href ?? ""}
      accessibilityLabel={t("format.link")}
      placeholder="https://"
      onSubmit={(e) => link(e.text.trim())}
      class="h-7 w-64 px-2 text-sm text-foreground caret-primary placeholder:text-muted-foreground"
    />
  );
}

/** An address as people write it, with what it takes to work from anywhere. */
const whole = (to: string) =>
  /^[a-z][a-z\d+.-]*:/i.test(to) ? to : `${to.includes("@") ? "mailto:" : "https://"}${to}`;
