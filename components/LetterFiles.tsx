import { type Signal, Text, View } from "nsh";
import { t } from "nsh/i18n";
import type { DraftFile } from "../src/native";
import { size } from "../src/text";
import { IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";

/** The files that leave with a letter. */
export function LetterFiles(props: { files: Signal<DraftFile[]> }) {
  const { files } = props;
  return (
    <If when={files().length}>
      <View class="flex-row flex-wrap gap-2 px-4 pb-1">
        <Each of={files()} key={(file) => file.path}>
          {(file) => (
            <View class="h-8 flex-row items-center gap-2 rounded-[8px] border border-border bg-well pr-1 pl-2.5">
              <Icon name="paperclip" class="size-3.5" />
              <Text class="max-w-52 truncate text-sm text-foreground">{file().name}</Text>
              <Text class="text-xs text-faint">{size(file().size)}</Text>
              <IconButton
                small
                icon="x"
                label={t("file.remove", { name: file().name })}
                onPress={() => files.set(files().filter((f) => f.path !== file().path))}
              />
            </View>
          )}
        </Each>
      </View>
    </If>
  );
}
