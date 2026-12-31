import { keymap, signal, View } from "nsh";
import { chain, command, extendMarkRange, Input, type RichCommand, RichEditor, type RichEditorSession } from "nsh/base";
import { t } from "nsh/i18n";
import { attachPasted } from "../src/files";
import type { Letter } from "../src/letters";
import { IconButton } from "../ui/Button";
import type { IconName } from "../ui/icons";
import { typing } from "../ui/typing";
import { serif } from "./Paper";

/** What is being written, set the way it will arrive. */
export function Writing(props: { letter: Letter; autoFocus?: boolean; class?: string }) {
  const { editor, body } = props.letter;
  const selected = signal(false);
  return (
    <RichEditor
      editor={editor}
      autoFocus={props.autoFocus}
      autoCorrect
      autoCapitalize="sentences"
      accessibilityLabel={t("compose.body")}
      placeholder={t("compose.body")}
      {...typing}
      onChange={() => body.set(editor.getMarkdown().trimEnd())}
      onSelectionChange={({ selection }) => selected.set(!selection.empty)}
      onPasteFiles={({ paste }) => {
        // Some programs put a picture of the text they copy next to it, and the Finder the name of a file.
        if (paste.text && !paste.uris.length) editor.pasteHTML(paste.html) || editor.pasteText(paste.text);
        else void attachPasted(props.letter, paste);
      }}
      bubbleMenu={selected() ? <Formats editor={editor} /> : undefined}
      // As it is set once it is written, to the line.
      class={`${serif} text-lg text-blue-ink ${props.class ?? ""}`}
      classes={{
        content: "gap-[14px]",
        placeholder: "text-blue-ink/75",
        caret: "bg-primary",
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

/** What can be done to the selected words: over them, or in a line of its own on the `blue` sheet. */
export function Formats(props: { editor: RichEditorSession; blue?: boolean }) {
  const { editor } = props;
  const revision = signal(editor.revision);
  editor.on("revision", (now) => revision.set(now.revision));
  const active = (name: string) => (revision(), editor.isActive(name));
  const linking = signal(false);
  return (
    <View
      class={`flex-row items-center gap-0.5 ${props.blue ? "" : "rounded-[11px] bg-popover-solid p-1 shadow-lg ring-1 ring-border"}`}
    >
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
