import { keymap, Text, View } from "nsh";
import { t } from "nsh/i18n";

const words: Record<string, () => string> = { escape: () => "Esc", space: () => t("shortcuts.space") };

/** The keys of a shortcut as they are written on this machine. The key for "larger" is "=", but one looks for "+". */
export const keys = (shortcut: string) =>
  words[shortcut]?.() ?? keymap.label(shortcut).replace(/=$/, "+").replace(/-$/, "−");

/** A shortcut as the keys to press together, in a hint or a list of shortcuts. */
export function Key(props: { shortcut: string }) {
  return (
    <View class="flex-row gap-1">
      <Each of={keys(props.shortcut).split(/(?<=[⌃⌥⇧⌘])|\+(?=.)/)}>
        {(key) => (
          <View class="min-h-6 min-w-[26px] items-center justify-center rounded-[6px] border border-b-2 border-input bg-hover px-1.5">
            <Text class="text-xs font-medium text-foreground">{key()}</Text>
          </View>
        )}
      </Each>
    </View>
  );
}
