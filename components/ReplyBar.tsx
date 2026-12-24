import { Text, View } from "nsh";
import { t } from "nsh/i18n";
import { answer, forward, reply } from "../src/letters";
import { drafts } from "../src/mail";
import type { Conversation, DraftState } from "../src/native";
import { nameOf, spaced } from "../src/text";
import { IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { Composer } from "./Composer";
import { by } from "./DraftCard";

/** Where an answer starts: a line under the conversation that becomes the letter. */
export function ReplyBar(props: { open: Conversation }) {
  const to = () => props.open.messages.findLast((m) => !m.outgoing) ?? props.open.messages.at(-1);
  const many = () => {
    const message = to();
    return message !== undefined && message.to.length + message.cc.length > 1;
  };
  const written = (state: DraftState) =>
    drafts().find((d) => d.threadId === props.open.thread.id && d.kind === "reply" && d.state === state);
  /** What was begun and left waits here, not for the list to show it. */
  const begun = () => written("editing");
  return (
    <If
      when={reply()}
      else={
        // An answer an agent wrote is on the page already.
        <If when={to()?.kind === "person" && (begun() || !written("waiting"))}>
          <View class="items-center px-10 pt-1 pb-5">
            <View class="h-11 w-full max-w-[680px] flex-row items-center gap-1 rounded-[12px] border border-input bg-card pr-2 shadow-xs">
              <View
                role="button"
                accessibilityLabel={t("act.reply")}
                onPress={() => answer(false)}
                class="h-full flex-1 flex-row items-center gap-2.5 rounded-l-[12px] pl-3.5"
              >
                <Icon name="reply" />
                <If
                  when={begun()}
                  else={
                    <Text class="truncate flex-1 text-sm text-faint">
                      {spaced(t("reply.to", { name: to() ? nameOf(to()!.from) : "" }))}
                    </Text>
                  }
                >
                  {(draft) => (
                    <Text class="truncate flex-1 text-sm text-muted-foreground">
                      <Text class={`font-medium ${draft().agent ? "text-agent" : "text-primary"}`}>
                        {draft().agent ? by(draft()) : t("draft")}
                      </Text>
                      {`  ${draft().body.replace(/\s+/g, " ")}`}
                    </Text>
                  )}
                </If>
              </View>
              <If when={many()}>
                <IconButton
                  icon="reply-all"
                  label={t("act.replyAll")}
                  shortcut="shift+r"
                  onPress={() => answer(true)}
                />
              </If>
              <IconButton icon="forward" label={t("act.forward")} shortcut="f" onPress={() => forward()} />
            </View>
          </View>
        </If>
      }
    >
      {(letter) => <Composer letter={letter()} />}
    </If>
  );
}
