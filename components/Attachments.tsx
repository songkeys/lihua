import { cleanup, Image, keymap, Text, untracked, View, type ViewRef } from "nsh";
import { t } from "nsh/i18n";
import { pathToFileURL } from "url";
import type { Attachment } from "../src/native";
import { attachmentItems, openFile, saveFile, savesAll, savingAll } from "../src/files";
import { along, forget, peek, point, quick, shows } from "../src/peek";
import { look, type Picture, pictureItems, placeOf } from "../src/pictures";
import { fileLabel, size } from "../src/text";
import { windowHere } from "../src/windows";
import { Button, IconButton } from "../ui/Button";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { asking } from "../ui/Menu";
import { touch } from "../ui/touch";

export function icon(file: Attachment): IconName {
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

export function SaveAll(props: { files: Attachment[]; class?: string }) {
  let button: ViewRef | undefined;
  const { saved, save } = savingAll(() => props.files);
  const label = savesAll ? (touch ? "file.saveAll.touch" : "file.saveAll") : "file.shareAll";
  return (
    <Button
      ref={(view) => (button = view)}
      small
      kind="quiet"
      icon={saved() ? "check" : savesAll ? "download" : "share"}
      iconClass={saved() ? "tint-done" : undefined}
      label={saved() || t(label)}
      disabled={!props.files.length}
      onPress={() => void save(button)}
      class={`self-start ${props.class ?? ""}`}
    />
  );
}

/** What came with a letter: pictures as pictures, the rest by name. */
export function Attachments(props: { files: Attachment[] }) {
  const files = () => along(props.files);
  const pictures = () => files().filter(shows);
  const named = () => files().filter((file) => !shows(file));
  const views = new Map<string, ViewRef>();
  const window = windowHere();
  const it = (file: Attachment) => ({
    all: files(),
    at: files().findIndex(({ id }) => id === file.id),
    window,
    place: () => placeOf(views.get(file.id)),
  });
  /** Space looks into the one that the pointer is on, and into one that has the focus instead of opening it. */
  function looks(file: () => Attachment) {
    let unbind: (() => void) | undefined;
    cleanup(() => forget(untracked(file)));
    return {
      onMouseMove: () => point(it(file())),
      onMouseLeave: () => point(null),
      onFocus: () => {
        if (quick) unbind = keymap.bind("space", () => void peek(it(file())), { forFocus: true });
      },
      onBlur: () => unbind?.(),
    };
  }
  const picture = (from: Attachment): Picture => ({
    from,
    about: from.name,
    place: () => placeOf(views.get(from.id)),
  });
  const closer = (file: Attachment) => look({ all: pictures().map(picture), at: pictures().indexOf(file), window });
  return (
    <If when={files().length}>
      <View class="mt-5 gap-2.5">
        <If when={pictures().length}>
          <View class="flex-row flex-wrap gap-2.5">
            <Each of={pictures()} key={(file) => file.id}>
              {(file) => (
                <View
                  ref={(view) => views.set(untracked(file).id, view)}
                  role="button"
                  accessibilityLabel={file().name}
                  onPress={() => closer(file())}
                  {...looks(file)}
                  {...asking(() => pictureItems(picture(file()), () => closer(file())), window)}
                  class={`group overflow-hidden rounded-[10px] ring-1 ring-border active:opacity-85 ${focus}`}
                >
                  <Image src={pathToFileURL(file().path!).href} class="h-44 w-64 object-cover" />
                  <If when={!touch}>
                    <View class="absolute top-2 right-2 rounded-full bg-popover-solid opacity-0 shadow-md ring-1 ring-border transition-opacity duration-120 group-hover:opacity-100 focus-within:opacity-100">
                      <Save file={file()} />
                    </View>
                  </If>
                </View>
              )}
            </Each>
          </View>
        </If>
        <If when={named().length}>
          <View class="flex-row flex-wrap gap-2.5">
            <Each of={named()} key={(file) => file.id}>
              {(file) => (
                <View
                  ref={(view) => views.set(untracked(file).id, view)}
                  role="button"
                  accessibilityLabel={fileLabel(file())}
                  onPress={() => void openFile(file())}
                  {...looks(file)}
                  {...asking(() => attachmentItems(file(), () => void peek(it(file()))), window)}
                  class={`min-h-12 max-w-full flex-row items-center py-1.5 gap-2.5 rounded-[10px] border border-input pr-2 pl-3 transition-colors duration-120 hover:bg-hover active:bg-press ${focus}`}
                >
                  <Icon name={icon(file())} />
                  <View class="shrink">
                    <Text class="truncate text-sm font-medium text-foreground">{file().name}</Text>
                    <If when={file().size}>
                      {(bytes) => <Text class="text-xs text-muted-foreground">{size(bytes())}</Text>}
                    </If>
                  </View>
                  <If when={!touch}>
                    <Save file={file()} class="ml-1" />
                  </If>
                </View>
              )}
            </Each>
          </View>
        </If>
        <If when={files().length > 1}>
          <SaveAll files={files()} class="-mt-1 -ml-2.5" />
        </If>
      </View>
    </If>
  );
}
