import { batch, computed, effect, signal, Text, untracked, View, type ViewRef } from "nsh";
import { Collapsible, TextView } from "nsh/base";
import { Menu } from "nsh/desktop";
import { t } from "nsh/i18n";
import { missingPictures, openPicture } from "../src/files";
import { messageItems } from "../src/menus";
import { engine, type Message, type Person } from "../src/native";
import { fetchRest, laidOut, openLink, passBy, showPictures, turn } from "../src/reader";
import { cutOff, isUser } from "../src/mail";
import { aloud, coming, fullDate, moment, nameOf, senderOf } from "../src/text";
import { Button, IconButton } from "../ui/Button";
import { focus } from "../ui/focus";
import { oneLine } from "../ui/line";
import { hang } from "../ui/menu";
import { Tip } from "../ui/Tip";
import { Attachments } from "./Attachments";
import { unfold } from "./motion";
import { Original, Ways } from "./Original";
import { serif } from "./Paper";
import { Mark, OWN, Stamp } from "./Stamp";

const onWhite = { quiet: "text-muted-foreground", line: "border-input", rule: "bg-input", well: "bg-well" };
const onBlue = { quiet: "text-blue-ink/85", line: "border-blue-ink/30", rule: "bg-blue-ink/30", well: "bg-blue-line" };
/** How letters are set: one column, quiet quotes, nothing the sender chose. People's are set like print. */
const setting = (root: string, code: string, { quiet, line, rule, well } = onWhite) => ({
  root,
  heading1: "text-2xl font-semibold",
  heading2: "text-xl font-semibold",
  heading3: "font-semibold",
  heading4: "font-semibold",
  heading5: "font-semibold",
  heading6: "font-semibold",
  strong: "font-semibold",
  link: "text-primary underline",
  blockquote: `border-l-2 pl-3.5 ${line} ${quiet}`,
  listMarker: quiet,
  rule: `my-1 h-px ${rule}`,
  code: `rounded-[4px] ${code} ${well}`,
  codeBlock: `rounded-[10px] ${well}`,
  codeBlockCode: "p-3 text-sm",
  image: "overflow-hidden rounded-[8px]",
  tableGrid: `overflow-hidden rounded-[8px] ${line}`,
  tableCell: `px-3 py-2 text-sm ${line}`,
  // The engine keeps no colors: this is small print, and the next is a block of it.
  textStyle: `text-sm ${quiet}`,
  custom: `text-sm ${quiet}`,
});
export const lettering = {
  person: setting(`gap-[14px] ${serif} text-lg text-foreground`, "text-base"),
  machine: setting("gap-[13px] text-base text-foreground", "text-sm"),
  mine: setting(`gap-[14px] ${serif} text-lg text-blue-ink`, "text-base", onBlue),
};
export const asides = [{ name: "aside", tag: "aside" }];

export const named = (person: Person) => (isUser(person.address) ? t("you") : nameOf(person));

/** The words themselves, or those of the letters before it that it quotes. */
function Words(props: { of: Message; html: string; quiet?: boolean }) {
  const classes = () => lettering[props.of.outgoing ? "mine" : props.of.kind === "person" ? "person" : "machine"];
  return (
    <TextView
      html={props.html}
      extensions={asides}
      classes={props.quiet ? { ...classes(), root: `${classes().root} opacity-75` } : classes()}
      selectable
      onLinkPress={(e) => openLink(e.url, props.of)}
      onImagePress={(e) => openPicture(props.of, e.image.src)}
    />
  );
}

/** What a letter says, with what came along. In a row of its conversation it is `inset`. */
export function MessageBody(props: { message: Message; inset?: boolean }) {
  const message = () => props.message;
  const history = signal(false);
  // A server sends pictures when somebody looks at the letter, and each shows once it is here.
  const bare = computed(() => !cutOff() && missingPictures(message()).length > 0);
  effect(() => {
    if (bare()) void engine.fetchFiles(untracked(() => missingPictures(message())).map(({ id }) => id)).catch(() => {});
  });
  return (
    <View onContextMenu={() => void Menu.popup(messageItems(message()))}>
      <If when={!laidOut(message())} else={<Original message={message()} inset={props.inset} />}>
        <If when={message().html} else={<Blank message={message()} />}>
          <Words of={message()} html={message().html} />
        </If>
        <If when={message().history}>
          <View class="mt-5 self-start">
            <Button
              small
              kind="quiet"
              icon={history() ? "chevron-down" : "chevron-right"}
              label={t("history")}
              onPress={() => history.update((on) => !on)}
              class="-ml-3"
            />
          </View>
          <If when={history()}>
            <View class="mt-3">
              <Words of={message()} html={message().history} quiet />
            </View>
          </If>
        </If>
      </If>
      <If when={message().held !== "whole"}>
        <Rest of={message()} />
      </If>
      <Attachments files={message().attachments} />
    </View>
  );
}

/**
 * Another letter of the conversation: one line, until somebody wants to read it. Unread ones are open, except on the
 * blue sheet of a letter that the user wrote. Whatever is not of its colour lies there on a piece of its own, which
 * needs no line to part it from the next.
 */
export function MessageRow(props: { message: Message; on: "white" | "blue"; doubtful?: boolean }) {
  const message = () => props.message;
  const open = signal(untracked(() => props.on === "white" && props.message.unread));
  /** Whether it was open before. What nobody asks for need not be laid out. */
  const known = signal(untracked(open));
  let row!: ViewRef;
  let more!: ViewRef;
  const toggle = () => {
    batch(() => {
      known.set(true);
      open.update((on) => !on);
    });
    if (open()) row.reveal({ vertical: "nearest" });
  };
  const who = () => (message().outgoing ? t("me") : senderOf(message()));
  const other = () => message().outgoing === (props.on === "white");
  const piece = () => (other() ? (message().outgoing ? "bg-blue" : "bg-paper") : "");
  const quiet = () => (message().outgoing ? "text-blue-ink/85" : "text-muted-foreground");
  const line = () => (props.on === "blue" ? "border-blue-line" : "border-border");
  return (
    <Collapsible
      ref={row}
      open={open()}
      reveal
      revealSpring={unfold}
      class={other() ? "" : `border-b last:border-b-0 ${line()}`}
      content={
        <If when={known()}>
          <View class={other() ? `mb-3 rounded-[10px] px-6 py-5 ${piece()}` : "pt-2 pb-7"}>
            <Ways of={message()} class="mb-4" />
            <MessageBody inset message={message()} />
            <View class="mt-3 -mb-2 -ml-2.5 self-start">
              <IconButton
                ref={(view) => (more = view)}
                blue={message().outgoing}
                icon="ellipsis"
                label={t("act.more")}
                of={who()}
                onPress={() => void hang(more, messageItems(message()))}
              />
            </View>
          </View>
        </If>
      }
    >
      <View
        role="button"
        accessibilityLabel={aloud(who(), moment(message().date), message().snippet)}
        accessibilityState={{ expanded: open() }}
        onPress={toggle}
        onContextMenu={() => void Menu.popup(messageItems(message()))}
        class={`-mx-3 my-1.5 h-12 flex-row items-center gap-3 rounded-[10px] px-3 transition-colors duration-120 ${piece()} ${message().outgoing ? "hover:bg-blue-low" : "hover:bg-hover"} ${focus}`}
      >
        <If when={!message().outgoing} else={<Stamp of={OWN} class="w-6" />}>
          <If
            when={message().kind === "person"}
            else={
              <Mark
                of={message().from.address}
                name={senderOf(message())}
                doubtful={props.doubtful}
                class="size-6"
              />
            }
          >
            <Stamp
              of={message().from.address}
              name={senderOf(message())}
              doubtful={props.doubtful}
              class="w-6"
            />
          </If>
        </If>
        <Text class={`shrink-0 text-sm font-medium ${message().outgoing ? "text-blue-ink" : "text-foreground"}`}>
          {who()}
        </Text>
        <Text
          class={`min-w-0 flex-1 text-sm transition-opacity duration-120 ${oneLine} ${quiet()} ${open() ? "opacity-0" : ""}`}
        >
          {message().snippet}
        </Text>
        <Text class={`text-xs ${quiet()}`} tooltip={<Tip label={fullDate(message().date)} />}>
          {moment(message().date)}
        </Text>
      </View>
    </Collapsible>
  );
}

/** Stands in for a letter without words. */
function Blank(props: { message: Message }) {
  const show = () => {
    showPictures(props.message);
    turn(props.message);
  };
  return (
    <If
      when={props.message.remoteImages}
      else={
        <If when={!props.message.attachments.length && props.message.held === "whole"}>
          <Text class="text-base text-muted-foreground">{t("blank")}</Text>
        </If>
      }
    >
      <View class="flex-row items-center gap-3">
        <Text class="text-base text-muted-foreground">{t("blank.pictures")}</Text>
        <Button small icon="image" label={t("original.pictures")} onPress={show} />
      </View>
    </If>
  );
}

/** Stands at the end of a letter while the rest of it comes in, or in its place. */
function Rest(props: { of: Message }) {
  const failed = signal<string | null>(null);
  const id = computed(() => props.of.id);
  const fetch = () => fetchRest(id()).catch((error: Error) => failed.set(error.message));
  effect(() => {
    const one = id();
    void fetch();
    return () => passBy(one);
  });
  const again = () => {
    failed.set(null);
    void fetch();
  };
  return (
    <View class="mt-4 flex-row items-center gap-3">
      <Text class="shrink text-sm text-muted-foreground">{failed() ?? coming(props.of)}</Text>
      <If when={failed()}>
        <Button small label={t("rest.again")} onPress={again} />
      </If>
    </View>
  );
}
