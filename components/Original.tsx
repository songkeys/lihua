import { cleanup, computed, signal, Text, View, WebView } from "nsh";
import { t } from "nsh/i18n";
import { settings } from "../src/mail";
import { engine, type Message } from "../src/native";
import { openLink, original } from "../src/reader";
import { nameOf } from "../src/text";
import { Button } from "../ui/Button";

/** A message as its sender laid it out, in a page that runs nothing and loads only what the user lets it. */
export function Original(props: { message: Message }) {
  const pictures = signal(settings().remoteImages);
  const html = computed(() => engine.original(props.message.id, pictures()));
  cleanup(() => original.set(null));
  return (
    <View class="flex-1">
      <View class="h-10 shrink-0 flex-row items-center gap-1 border-b border-border pr-3 pl-10">
        <Text class="min-w-0 flex-1 truncate text-xs text-faint">
          {t("original.from", { name: nameOf(props.message.from) })}
        </Text>
        <If when={props.message.remoteImages && !pictures()}>
          <Button small kind="quiet" icon="image" label={t("original.pictures")} onPress={() => pictures.set(true)} />
        </If>
        <Button small kind="quiet" label={t("original.close")} shortcut="escape" onPress={() => original.set(null)} />
      </View>
      <WebView
        class="flex-1 bg-white"
        html={html()}
        javaScriptEnabled={false}
        incognito
        allowNavigation={[]}
        // The page goes nowhere itself: what it wanted to open opens in the browser.
        onError={(e: { message: string; url?: string }) => e.url && openLink(e.url)}
      />
    </View>
  );
}
