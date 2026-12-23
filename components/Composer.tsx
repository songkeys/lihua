import { effect, type Signal, Text, View } from "nsh";
import { Input } from "nsh/base";
import { t } from "nsh/i18n";
import { attach, attachDropped } from "../src/files";
import { type Asking, askSendTime } from "../src/later";
import { close, discard, type Letter, popOut, ready, save, send } from "../src/letters";
import { accountOf } from "../src/mail";
import { nameOf } from "../src/text";
import { Button, IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { LetterFiles } from "./LetterFiles";

/** Saves a letter a moment after the last change to it. */
export function keepSaved(letter: Letter) {
  effect(() => {
    save.watch(letter);
    const timer = setTimeout(() => save(letter), 700);
    return () => clearTimeout(timer);
  });
}

/** What a letter can do, under it. One in a window of its own asks for a time there. */
export function LetterActions(props: { letter: Letter; asking?: Signal<Asking | null> }) {
  const { letter } = props;
  return (
    <View class="flex-row items-center gap-1 p-2.5">
      <Button
        kind="primary"
        icon="arrow-up"
        label={t("compose.send")}
        shortcut="mod+enter"
        disabled={!ready(letter)}
        onPress={() => send(letter)}
      />
      <IconButton
        icon="calendar-clock"
        label={t("compose.sendLater")}
        disabled={!ready(letter)}
        onPress={() => askSendTime((at) => send(letter, at), props.asking)}
      />
      <IconButton icon="paperclip" label={t("compose.attach")} onPress={() => void attach(letter.files)} />
      <View class="flex-1" />
      <IconButton icon="trash-2" label={t("compose.discard")} onPress={() => discard(letter)} />
      <If when={!props.asking}>
        <IconButton icon="external-link" label={t("compose.window")} onPress={() => popOut(letter)} />
        <IconButton icon="chevron-down" label={t("close")} shortcut="escape" onPress={() => close(letter)} />
      </If>
    </View>
  );
}

/** The user's own ending, shown where it will be. */
export function Signature(props: { letter: Letter }) {
  const signature = () => accountOf(props.letter.accountId())?.signature.trim();
  return (
    <If when={signature()}>
      <Text class="text-sm text-faint">{signature()}</Text>
    </If>
  );
}

/** The reply under a conversation, while it is written. */
export function Composer(props: { letter: Letter }) {
  const { letter } = props;
  keepSaved(letter);
  return (
    <View class="items-center px-10 pt-1 pb-5">
      <View
        class={`w-full max-w-[680px] rounded-[14px] border bg-card shadow-md ${letter.agent ? "border-agent-line" : "border-input"}`}
        onFileDrop={(e) => void attachDropped(letter.files, e)}
      >
        <View class="flex-row items-center gap-2 px-4 pt-3">
          <Icon name="reply" class="size-3.5 tint-faint" />
          <Text class="flex-1 truncate text-xs text-faint">
            {[...letter.to(), ...letter.cc()].map(nameOf).join(", ")}
          </Text>
          <If when={letter.agent}>
            <Icon name="bot" class="size-3.5 tint-agent" />
            <Text class="text-xs text-agent">{letter.agent}</Text>
          </If>
        </View>
        <Input
          multiline
          autoFocus
          accessibilityLabel={t("compose.body")}
          value={letter.body()}
          onChange={(e) => letter.body.set(e.value)}
          placeholder={t("compose.body")}
          class="max-h-80 min-h-28 px-4 py-2.5 text-base text-foreground placeholder:text-faint"
        />
        <LetterFiles files={letter.files} />
        <LetterActions letter={letter} />
      </View>
    </View>
  );
}
