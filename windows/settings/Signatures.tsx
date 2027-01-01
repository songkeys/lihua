import { effect, signal, Text, untracked, View } from "nsh";
import { t } from "nsh/i18n";
import { Signed } from "../../components/Outgoing";
import { paper } from "../../components/Paper";
import { Formats, Writing } from "../../components/Writing";
import { attachDropped } from "../../src/files";
import { accounts, attempt, signatures } from "../../src/mail";
import { engine, type Signature } from "../../src/native";
import { shown } from "../../src/placed";
import { type Edited, edited, finish, rewrite, said, signatureOf, titleOf } from "../../src/signatures";
import { aloud } from "../../src/text";
import { Button, IconButton } from "../../ui/Button";
import { confirm } from "../../ui/confirm";
import { Field, Group, Setting } from "../../ui/Form";
import { Select } from "../../ui/Select";

/** All of them, or the one that is being written. */
export const Signatures = () => (
  <If when={edited()} else={<All />}>
    {(one) => <Editor of={one()} />}
  </If>
);

function All() {
  const none = () => !signatures().length;
  return (
    <>
      <View class="gap-3">
        <If when={none()}>
          <Text class="mb-1 text-sm text-faint">{t("signature.note")}</Text>
        </If>
        <Each of={signatures()} key={({ id }) => id}>
          {(one) => <Card of={one()} />}
        </Each>
        <Button
          kind={none() ? "primary" : "plain"}
          icon="plus"
          label={t("signature.new…")}
          onPress={() => rewrite()}
          class="mt-1 self-start"
        />
      </View>
      <If when={!none()}>
        <Group title={t("signature.usual")} note={t("signature.usual.note")}>
          <Each of={accounts()} key={({ id }) => id}>
            {(account) => (
              <Setting
                label={account().label}
                lead={<View class={`size-2.5 rounded-full bg-account-${account().color + 1}`} />}
              >
                <View class="max-w-60">
                  <Select
                    label={aloud(t("signature"), account().label)}
                    value={signatureOf({ accountId: account().id, signature: null })?.id ?? ""}
                    options={[
                      ...signatures().map((one) => ({ value: one.id, title: titleOf(one) })),
                      { value: "", title: t("signature.none") },
                    ]}
                    onChange={(signature) => attempt(() => engine.updateAccount(account().id, { signature }))}
                  />
                </View>
              </Setting>
            )}
          </Each>
        </Group>
      </If>
    </>
  );
}

const sheet = `rounded-[10px] ${paper.blue}`;

/** One as it stands under a letter, and what can be done with it. */
const Card = (props: { of: Signature }) => (
  <View class={`flex-row items-start gap-1 py-2 pr-2 pl-4 ${sheet}`}>
    <View class="min-w-0 flex-1 py-1.5">
      <Signed by={props.of} />
    </View>
    <IconButton
      blue
      icon="pencil"
      label={t("signature.edit")}
      of={titleOf(props.of)}
      onPress={() => rewrite(props.of)}
    />
    <IconButton
      blue
      icon="trash-2"
      label={t("signature.delete…")}
      of={titleOf(props.of)}
      onPress={() => void askToDelete(props.of)}
    />
  </View>
);

async function askToDelete({ id }: Signature) {
  if (await confirm(t("signature.delete.title"), t("signature.delete.note"), t("signature.delete")))
    attempt(() => engine.dropSignature(id));
}

function Editor(props: { of: Edited }) {
  const one = untracked(() => props.of);
  const { html, page, body } = one;
  const change = () => {
    // It begins as what the words are.
    if (!html() && !page() && body()) page.set(engine.smallPrint(body()));
    html.set(!html());
  };
  return (
    <View class={`gap-2 p-2 ${sheet}`} onFileDrop={(drop) => void attachDropped(one, drop, true)}>
      <If
        when={html()}
        else={
          <>
            <View
              class="min-h-40 cursor-text px-2 pt-1.5"
              focusable={false}
              accessible={false}
              onPress={() => one.editor.focus()}
            >
              <Writing small autoFocus on={one} />
            </View>
            <Formats blue on={one} />
          </>
        }
      >
        <Page of={one} />
      </If>
      <View class="flex-row items-center gap-2">
        <Button small kind="clear" label="HTML" on={html()} onPress={change} />
        <View class="flex-1" />
        <Button small kind="clear" label={t("cancel")} onPress={() => edited.set(null)} />
        <Button small kind="primary" label={t("signature.save")} disabled={!said(one)} onPress={() => finish(one)} />
      </View>
    </View>
  );
}

/** HTML of the user's own, and under it what comes of that. */
function Page(props: { of: Edited }) {
  const { page } = untracked(() => props.of);
  const seen = signal(untracked(page));
  effect(() => {
    const now = page();
    const timer = setTimeout(() => seen.set(now), 300);
    return () => clearTimeout(timer);
  });
  return (
    <>
      <Field
        multiline
        autoFocus
        label="HTML"
        takes="code"
        value={page()}
        placeholder={t("signature.page")}
        onChange={(text) => page.set(text)}
        class="h-52 font-mono"
      />
      <If when={seen().trim()}>
        <Signed by={{ body: seen(), html: true, files: shown(seen()) }} />
      </If>
    </>
  );
}
