import { batch, cleanup, effect, type Signal, Text, View } from "nsh";
import { t } from "nsh/i18n";
import { attach, attachDropped } from "../src/files";
import { type Asking, askSendTime } from "../src/later";
import { close, discard, type Letter, popOut, ready, save, send } from "../src/letters";
import { accountOf, accounts, conversation } from "../src/mail";
import type { Account } from "../src/native";
import { nameOf } from "../src/text";
import { Button, IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { Select } from "../ui/Select";
import { LetterFiles } from "./LetterFiles";
import { Writing } from "./Writing";

/** Saves a letter a moment after the last change to it, and when it leaves the screen. */
export function keepSaved(letter: Letter) {
  effect(() => {
    save.watch(letter);
    const timer = setTimeout(() => save(letter), 700);
    return () => clearTimeout(timer);
  });
  cleanup(() => save(letter));
}

/** The address a letter goes out from, where there are several. */
export function From(props: { letter: Letter; among: Account[] }) {
  const { letter } = props;
  const addresses = () =>
    props.among.flatMap(({ id, email, aliases, color }) =>
      [email, ...aliases].map((title) => ({ value: `${id} ${title}`, title, dot: `bg-account-${color + 1}` })),
    );
  const choose = (value: string) => {
    const [accountId, address] = value.split(" ");
    batch(() => {
      letter.accountId.set(accountId);
      letter.from.set(address);
    });
  };
  return (
    <If when={addresses().length > 1}>
      <Select
        quiet
        label={t("compose.from")}
        value={`${letter.accountId()} ${letter.from()}`}
        options={addresses()}
        onChange={choose}
      />
    </If>
  );
}

/** Sends a letter. One that answers the open conversation can settle it with the same press. */
export function SendButtons(props: {
  answers: boolean;
  keys: boolean;
  disabled?: boolean;
  onSend: (done: boolean) => void;
}) {
  const settles = () => props.answers && ["inbox", "later"].includes(conversation()?.thread.place ?? "");
  return (
    <View class="flex-row gap-px">
      <Button
        kind="primary"
        icon="arrow-up"
        label={t("compose.send")}
        shortcut={props.keys ? "mod+enter" : undefined}
        disabled={props.disabled}
        onPress={() => props.onSend(false)}
        class={settles() ? "rounded-r-[3px]" : ""}
      />
      <If when={settles()}>
        <IconButton
          primary
          icon="check"
          label={t("compose.sendDone")}
          shortcut={props.keys ? "mod+shift+enter" : undefined}
          disabled={props.disabled}
          onPress={() => props.onSend(true)}
          class="rounded-l-[3px]"
        />
      </If>
    </View>
  );
}

/** What a letter can do, under it. One in a window of its own asks for a time there. */
export function LetterActions(props: { letter: Letter; asking?: Signal<Asking | null> }) {
  const { letter } = props;
  return (
    <View class="flex-row items-center gap-1 p-2.5">
      <SendButtons keys answers={!props.asking} disabled={!ready(letter)} onSend={(done) => send(letter, { done })} />
      <IconButton
        icon="calendar-clock"
        label={t("compose.sendLater")}
        disabled={!ready(letter)}
        onPress={() => askSendTime((at) => send(letter, { at }), props.asking)}
      />
      <IconButton
        icon="paperclip"
        label={t("compose.attach")}
        onPress={() => void attach(letter.files).then(() => letter.editor.focus())}
      />
      <View class="flex-1" />
      <IconButton icon="trash-2" label={t("compose.discard")} onPress={() => discard(letter)} />
      <If when={!props.asking}>
        <IconButton icon="external-link" label={t("compose.window")} onPress={() => popOut(letter)} />
        <IconButton icon="chevron-down" label={t("close")} shortcut="escape" onPress={() => close(letter)} />
      </If>
    </View>
  );
}

/** The ending an account puts under its letters, shown where it will be. */
export function Signature(props: { of: string }) {
  const signature = () => accountOf(props.of)?.signature.trim();
  return (
    <If when={signature()}>
      <Text class="pt-3.5 text-sm text-faint">{signature()}</Text>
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
          <From letter={letter} among={accounts().filter(({ id }) => id === letter.accountId())} />
          <If when={letter.agent}>
            <Icon name="bot" class="size-3.5 tint-agent" />
            <Text class="text-xs text-agent">{letter.agent}</Text>
          </If>
        </View>
        <Writing letter={letter} autoFocus class="max-h-80 min-h-28 px-4 py-2.5" />
        <LetterFiles files={letter.files} />
        <LetterActions letter={letter} />
      </View>
    </View>
  );
}
