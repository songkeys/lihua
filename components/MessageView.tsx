import { computed, effect, signal, Text, untracked, View } from "nsh";
import { TextView } from "nsh/base";
import { Menu } from "nsh/desktop";
import { t } from "nsh/i18n";
import { missingPictures, openPicture } from "../src/files";
import { answer } from "../src/letters";
import { messageItems } from "../src/menus";
import { engine, type Message, type Person } from "../src/native";
import { openLink, openOriginal } from "../src/reader";
import { coming, fullDate, moment, nameOf, spaced } from "../src/text";
import { accounts, cutOff } from "../src/mail";
import { Button, IconButton } from "../ui/Button";
import { Tip } from "../ui/Tip";
import { Attachments } from "./Attachments";
import { Mark, Stamp } from "./Stamp";

/** How letters are set: one column, quiet quotes, nothing the sender chose. */
export const lettering = {
  root: "gap-[13px] text-base text-foreground",
  heading1: "font-letter text-xl font-semibold",
  heading2: "text-[17px]/[24px] font-semibold",
  heading3: "text-base font-semibold",
  heading4: "text-base font-semibold",
  heading5: "text-base font-semibold",
  heading6: "text-base font-semibold",
  strong: "font-semibold",
  link: "text-primary underline",
  blockquote: "border-l-2 border-input pl-3.5 text-muted-foreground",
  listMarker: "text-faint",
  rule: "my-1 h-px bg-border",
  code: "rounded-[4px] bg-well text-[13px]",
  codeBlock: "rounded-[10px] bg-well",
  codeBlockCode: "p-3 text-[13px]/[20px]",
  image: "overflow-hidden rounded-[10px]",
  tableGrid: "overflow-hidden rounded-[8px] border-border",
  tableCell: "border-border px-3 py-2 text-sm",
  // The engine keeps no colors: this is small print, and the next is a block of it.
  textStyle: "text-xs text-faint",
  custom: "text-xs/[18px] text-faint",
};
const asides = [{ name: "aside", tag: "aside" }];

const mine = ({ address }: Person) =>
  accounts().some(({ email, aliases }) => [email, ...aliases].includes(address.toLowerCase()));
const named = (person: Person) => (mine(person) ? t("you") : nameOf(person));

export function MessageView(props: { message: Message; first: boolean; open: boolean; onToggle?: () => void }) {
  const message = () => props.message;
  const history = signal(false);
  const details = signal(false);
  // A server sends pictures when somebody looks at the letter, and each shows once it is here.
  const bare = computed(() => props.open && !cutOff() && missingPictures(message()).length > 0);
  effect(() => {
    if (bare()) void engine.fetchFiles(untracked(() => missingPictures(message())).map(({ id }) => id)).catch(() => {});
  });
  const to = () => [...message().to, ...message().cc].map(named).join(", ");
  const who = () => (message().outgoing ? t("me") : nameOf(message().from));
  const face = () =>
    message().kind === "person" ? (
      <Stamp name={nameOf(message().from)} address={message().from.address} />
    ) : (
      <View class="w-8 items-center pt-0.5">
        <Mark name={nameOf(message().from)} class="size-8" />
      </View>
    );
  return (
    <View
      class={`group ${props.first ? "" : "border-t border-border"}`}
      onContextMenu={() => void Menu.popup(messageItems(message()))}
    >
      <View
        role={props.onToggle ? "button" : undefined}
        accessibilityLabel={`${who()}, ${moment(message().date)}`}
        accessibilityState={props.onToggle ? { expanded: props.open } : undefined}
        onPress={props.onToggle}
        class="flex-row items-center gap-3 py-4"
      >
        {face()}
        <View class="min-w-0 flex-1">
          <View class="flex-row items-center gap-2">
            <Text class="truncate shrink text-sm font-semibold text-foreground">{who()}</Text>
            <If when={details() && !message().outgoing}>
              <Text class="select-text truncate shrink text-xs text-faint">{message().from.address}</Text>
            </If>
          </View>
          <If when={props.open} else={<Text class="truncate text-sm text-faint">{message().snippet}</Text>}>
            <View onPress={() => details.update((on) => !on)} class="self-start">
              <Text class={`text-xs text-faint ${details() ? "line-clamp-6" : "truncate"}`}>
                {spaced(t("to", { names: to() }))}
              </Text>
            </View>
          </If>
        </View>
        <If when={props.open}>
          <View class="flex-row opacity-0 transition-opacity duration-120 group-hover:opacity-100">
            <IconButton
              small
              icon="reply"
              label={t("act.reply")}
              shortcut="r"
              onPress={() => answer(false, message())}
            />
            <IconButton
              small
              icon="ellipsis"
              label={t("act.more")}
              onPress={() => void Menu.popup(messageItems(message()))}
            />
          </View>
        </If>
        <Text class="text-xs text-faint" tooltip={<Tip label={fullDate(message().date)} />}>
          {moment(message().date)}
        </Text>
      </View>
      <If when={props.open}>
        <View class="pb-6">
          <If when={message().html} else={<Blank message={message()} />}>
            <TextView
              html={message().html}
              extensions={asides}
              classes={lettering}
              selectable
              onLinkPress={(e) => openLink(e.url)}
              onImagePress={(e) => openPicture(message(), e.image.src)}
            />
          </If>
          <If when={message().history}>
            <View
              role="button"
              accessibilityLabel={t("history")}
              accessibilityState={{ expanded: history() }}
              onPress={() => history.update((on) => !on)}
              tooltip={<Tip label={t("history")} />}
              class="mt-4 h-4 w-8 items-center justify-center self-start rounded-[5px] bg-press hover:bg-selected"
            >
              <View class="flex-row gap-[3px]">
                <View class="size-[3px] rounded-full bg-muted-foreground" />
                <View class="size-[3px] rounded-full bg-muted-foreground" />
                <View class="size-[3px] rounded-full bg-muted-foreground" />
              </View>
            </View>
            <If when={history()}>
              <TextView
                html={message().history}
                extensions={asides}
                classes={{ ...lettering, root: "gap-[13px] text-base text-muted-foreground" }}
                selectable
                onLinkPress={(e) => openLink(e.url)}
                onImagePress={(e) => openPicture(message(), e.image.src)}
                class="mt-4"
              />
            </If>
          </If>
          <If when={message().held !== "whole"}>
            <Rest of={message()} />
          </If>
          <Attachments files={message().attachments} />
        </View>
      </If>
    </View>
  );
}

/** Stands in for a letter without words. */
function Blank(props: { message: Message }) {
  return (
    <If
      when={props.message.remoteImages}
      else={
        <If when={!props.message.attachments.length && props.message.held === "whole"}>
          <Text class="text-sm text-faint">{t("blank")}</Text>
        </If>
      }
    >
      <View class="flex-row items-center gap-3">
        <Text class="text-sm text-faint">{t("blank.pictures")}</Text>
        <Button small icon="image" label={t("original.pictures")} onPress={() => openOriginal(props.message, true)} />
      </View>
    </If>
  );
}

/** Stands at the end of a letter while the rest of it comes in, or in its place. */
function Rest(props: { of: Message }) {
  const failed = signal<string | null>(null);
  const fetch = () => engine.download(props.of.id).catch((error: Error) => failed.set(error.message));
  void fetch();
  const again = () => {
    failed.set(null);
    void fetch();
  };
  return (
    <View class="mt-4 flex-row items-center gap-3">
      <Text class="shrink text-sm text-faint">{failed() ?? coming(props.of)}</Text>
      <If when={failed()}>
        <Button small label={t("rest.again")} onPress={again} />
      </If>
    </View>
  );
}
