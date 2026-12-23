import { keymap, Text, View } from "nsh";

/** The keys of a shortcut as this machine writes them. */
export const keys = (shortcut: string) => keymap.label(shortcut);

/** A key cap in a hint or a list of shortcuts. */
export function Key(props: { shortcut: string }) {
  return (
    <View class="h-5 min-w-5 items-center justify-center rounded-[5px] border border-border bg-hover px-1.5">
      <Text class="text-[11px]/[14px] font-medium text-muted-foreground">{keys(props.shortcut)}</Text>
    </View>
  );
}
