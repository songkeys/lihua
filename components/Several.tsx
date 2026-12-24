import { Text, View } from "nsh";
import { Menu } from "nsh/desktop";
import { t } from "nsh/i18n";
import { askLater } from "../src/later";
import { block, filed, finish, strange, toInbox, welcome } from "../src/mail";
import { threadItems } from "../src/menus";
import type { Thread } from "../src/native";
import { Button, IconButton } from "../ui/Button";
import { Mark, Stamp } from "./Stamp";

/** As letters lie when they are held in one hand. */
const TILT = [-7, 4, -3, 6, -5];

/** Several letters at once, and what can be done with all of them. */
export function Several(props: { threads: Thread[] }) {
  const threads = () => props.threads;
  const name = (thread: Thread) => thread.senders.findLast((name) => name) ?? thread.recipients[0] ?? thread.address;
  return (
    <View class="flex-1 items-center justify-center" desktop={{ windowDrag: true }}>
      <View class="h-12 flex-row items-center gap-1.5" accessibilityElementsHidden>
        <Each of={threads().slice(0, TILT.length)} key={(thread) => thread.id}>
          {(thread, index) => (
            <View style={{ transform: [{ rotate: `${TILT[index()]}deg` }] }}>
              <If when={thread().kind === "person"} else={<Mark name={name(thread())} class="size-8" />}>
                <Stamp name={name(thread())} address={thread().address} cancelled={thread().place === "done"} />
              </If>
            </View>
          )}
        </Each>
      </View>
      <Text class="mt-4 font-letter text-xl font-medium text-muted-foreground">
        {t("several", { count: threads().length })}
      </Text>
      <View class="mt-5 flex-row items-center gap-2">
        <If
          when={threads().every(strange)}
          else={
            <If when={threads().every(filed)} else={<Unfiled />}>
              <Button icon="inbox" label={t("act.inbox")} onPress={() => toInbox()} />
            </If>
          }
        >
          <Button icon="check" label={t("screener.welcome")} shortcut="y" onPress={() => welcome()} />
          <Button icon="ban" label={t("screener.block")} shortcut="n" onPress={() => block()} />
        </If>
        <IconButton icon="ellipsis" label={t("act.more")} onPress={() => void Menu.popup(threadItems(threads()))} />
      </View>
    </View>
  );
}

const Unfiled = () => (
  <>
    <Button icon="clock" label={t("act.later")} shortcut="h" onPress={() => askLater()} />
    <Button icon="check" iconClass="tint-done" label={t("act.done")} shortcut="e" onPress={() => finish()} />
  </>
);
