import { Image, Text, View } from "nsh";
import { Menu } from "nsh/desktop";
import { t } from "nsh/i18n";
import { pathToFileURL } from "url";
import type { Attachment } from "../src/native";
import { attachmentItems, openFile, saveFile } from "../src/files";
import { fileLabel, size } from "../src/text";
import { IconButton } from "../ui/Button";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";

/** Whether a file is shown as a picture. What it is opened with goes by its name, so that has to say the same. */
const isPicture = ({ name, mime, path }: Attachment) =>
  path !== null && mime.startsWith("image/") && /\.(png|jpe?g|gif|webp|hei[cf]|avif|bmp|tiff?)$/i.test(name);

function icon(file: Attachment): IconName {
  if (file.mime.startsWith("image/")) return "image";
  if (/zip|compressed|tar/.test(file.mime)) return "file-archive";
  return /pdf|text|word|document/.test(file.mime) ? "file-text" : "file";
}

const Save = (props: { file: Attachment; class?: string }) => (
  <IconButton
    small
    icon="download"
    label={t("file.save")}
    of={props.file.name}
    onPress={() => void saveFile(props.file)}
    class={props.class}
  />
);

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
              onPress={() => void openFile(file())}
              onContextMenu={() => void Menu.popup(attachmentItems(file()))}
              class={`group overflow-hidden rounded-[10px] ring-1 ring-border active:opacity-85 ${focus}`}
            >
              <Image src={pathToFileURL(file().path!).href} class="h-44 w-64 object-cover" />
              <View class="absolute top-2 right-2 rounded-full bg-popover-solid opacity-0 shadow-md ring-1 ring-border transition-opacity duration-120 group-hover:opacity-100 focus-within:opacity-100">
                <Save file={file()} />
              </View>
            </View>
          )}
        </Each>
        <Each of={files().filter((file) => !isPicture(file))} key={(file) => file.id}>
          {(file) => (
            <View
              role="button"
              accessibilityLabel={fileLabel(file())}
              onPress={() => void openFile(file())}
              onContextMenu={() => void Menu.popup(attachmentItems(file()))}
              class={`min-h-12 max-w-full flex-row items-center py-1.5 gap-2.5 rounded-[10px] border border-input pr-2 pl-3 transition-colors duration-120 hover:bg-hover active:bg-press ${focus}`}
            >
              <Icon name={icon(file())} />
              <View class="shrink">
                <Text class="truncate text-sm font-medium text-foreground">{file().name}</Text>
                <If when={file().size}>
                  {(bytes) => <Text class="text-xs text-muted-foreground">{size(bytes())}</Text>}
                </If>
              </View>
              <Save file={file()} class="ml-1" />
            </View>
          )}
        </Each>
      </View>
    </If>
  );
}
