import { effect, Text, View } from "nsh";
import { Input } from "nsh/base";
import { t } from "nsh/i18n";
import { close, discard, type Letter, save, send } from "../src/letters";
import { nameOf } from "../src/text";
import { Button, IconButton } from "../ui/Button";

/** The reply under a conversation, while it is written. */
export function Composer(props: { letter: Letter }) {
  const { letter } = props;
  let timer: ReturnType<typeof setTimeout> | undefined;
  effect(() => {
    letter.body();
    clearTimeout(timer);
    timer = setTimeout(() => save(letter), 800);
    return () => clearTimeout(timer);
  });
  return (
    <View class="items-center px-10 pt-1 pb-5">
      <View class="w-full max-w-[680px] rounded-[14px] border border-input bg-card shadow-md">
        <Text class="px-4 pt-3 text-xs text-faint">{t("to", { names: letter.to().map(nameOf).join(", ") })}</Text>
        <Input
          multiline
          autoFocus
          value={letter.body()}
          onChange={(e) => letter.body.set(e.value)}
          placeholder={t("compose.body")}
          class="max-h-72 min-h-24 px-4 py-2 text-base text-foreground placeholder:text-faint"
        />
        <View class="flex-row items-center gap-2 p-2.5">
          <Button kind="primary" label={t("compose.send")} shortcut="mod+enter" onPress={() => send(letter)} />
          <View class="flex-1" />
          <IconButton icon="trash-2" label={t("compose.discard")} onPress={() => discard(letter)} />
          <IconButton icon="chevron-down" label={t("close")} shortcut="escape" onPress={() => close(letter)} />
        </View>
      </View>
    </View>
  );
}
