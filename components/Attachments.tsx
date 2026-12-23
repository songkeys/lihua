import { Image, Text, View } from "nsh";
import { Menu } from "nsh/desktop";
import { t } from "nsh/i18n";
import { pathToFileURL } from "url";
import type { Attachment } from "../src/native";
import { attachmentItems, openAttachment } from "../src/files";
import { size } from "../src/text";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";

const isPicture = (file: Attachment) => file.mime.startsWith("image/") && file.path !== null;

function icon(file: Attachment): IconName {
  if (file.mime.startsWith("image/")) return "image";
  if (/zip|compressed|tar/.test(file.mime)) return "file-archive";
  return /pdf|text|word|document/.test(file.mime) ? "file-text" : "file";
}

/** What came with a letter: pictures as pictures, the rest by name. */
export function Attachments(props: { files: Attachment[] }) {
  const files = () => props.files.filter((file) => !file.inline);
  return (
    <If when={files().length}>
      <View class="mt-5 flex-row flex-wrap gap-2.5">
        <Each of={files().filter(isPicture)} key={(file) => file.id}>
          {(file) => (
            <View
              role="button"
              accessibilityLabel={file().name}
              onPress={() => openAttachment(file())}
              onContextMenu={() => void Menu.popup(attachmentItems(file()))}
              class="overflow-hidden rounded-[10px] ring-1 ring-border active:opacity-85"
            >
              <Image src={pathToFileURL(file().path!).href} class="h-44 w-64 object-cover" />
            </View>
          )}
        </Each>
        <Each of={files().filter((file) => !isPicture(file))} key={(file) => file.id}>
          {(file) => (
            <View
              role="button"
              accessibilityLabel={`${file().name}, ${size(file().size)}`}
              onPress={() => openAttachment(file())}
              onContextMenu={() => void Menu.popup(attachmentItems(file()))}
              class="h-11 max-w-full flex-row items-center gap-2.5 rounded-[10px] border border-border bg-card pr-3.5 pl-3 hover:bg-well active:bg-press"
            >
              <Icon name={icon(file())} />
              <View class="shrink">
                <Text class="truncate text-sm font-medium text-foreground">{file().name}</Text>
                <Text class="text-xs text-faint">{size(file().size)}</Text>
              </View>
            </View>
          )}
        </Each>
      </View>
    </If>
  );
}
