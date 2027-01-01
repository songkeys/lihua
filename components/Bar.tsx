import { effect, Text, View, type ViewRef } from "nsh";
import { titleBar } from "nsh/desktop";
import { t } from "nsh/i18n";
import { askItems, readable } from "../src/assistants";
import { desk, TOP } from "../src/desk";
import { askFiles, FILES, filesOf } from "../src/enclosures";
import { askLater, asking, buttonFor, laterName, MORE, stand } from "../src/later";
import { forward, onDesk } from "../src/letters";
import {
  ahead,
  awaits,
  block,
  defers,
  filed,
  findHere,
  finish,
  Here,
  inHand,
  keeps,
  letGo,
  MAIN,
  type Open,
  page,
  picks,
  query,
  strange,
  toggleMute,
  togglePin,
  toInbox,
  trash,
  welcome,
} from "../src/mail";
import { threadItems } from "../src/menus";
import type { Thread } from "../src/native";
import { leavable, unsubscribe } from "../src/reader";
import { keyOf, keysOf } from "../src/shortcuts";
import { signingIn } from "../src/signin";
import { Button, IconButton } from "../ui/Button";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { MenuButton } from "../ui/Menu";
import { Tip } from "../ui/Tip";

/**
 * What can be done with the open letter, or with all that were picked, always in the same place over them. It is gone
 * while the user writes something of their own.
 */
export function Bar() {
  const seen = () => inHand().length > 0 && !onDesk() && !signingIn() && (page() !== "activity" || query() !== null);
  /** As wide as what lies there, short of the window's buttons where those are at the right. */
  const width = () =>
    Math.min(desk().letter.width + 2 * desk().step, desk().width - titleBar().right - desk().letter.left);
  return (
    <View
      class={`absolute flex-row items-center gap-2 transition-opacity duration-160 ${seen() ? "" : "pointer-events-none opacity-0"}`}
      disabled={!seen()}
      accessibilityElementsHidden={!seen()}
      style={{ top: 0, height: TOP, left: desk().letter.left, width: width() }}
      desktop={{ windowDrag: true }}
    >
      <Acts them={inHand()} picked={picks().length > 0} />
      <If when={picks().length} else={<One />}>
        <View class="flex-row items-center gap-1 pl-1">
          <Text class="text-sm text-muted-foreground" style={{ fontVariant: ["tabular-nums"] }}>
            {t("several", { count: picks().length })}
          </Text>
          <IconButton small icon="x" label={t("several.drop")} shortcut="escape" onPress={letGo} />
        </View>
      </If>
    </View>
  );
}

/** What is done most often with the letter that is open, or with those that were picked, and at its end a menu with the rest. */
export function Acts(props: { them: Thread[]; picked?: boolean }) {
  const at = Here();
  const them = () => props.them;
  const all = (are: (one: Thread) => boolean) => them().length > 0 && them().every(are);
  /** Whether it is one that the user sent. */
  const sent = () => at.sent() && !props.picked;
  const pinned = () => all((one) => one.pinned);
  let more!: ViewRef;
  effect(() => stand(MORE, more, at.window));
  return (
    <View class="flex-row items-center rounded-full bg-glass ring-1 ring-border">
      <If
        when={!sent()}
        else={
          <Act
            icon="forward"
            label={t("act.forward.word")}
            shortcut={keyOf("forward")}
            onPress={() => void forward(at)}
          />
        }
      >
        <If
          when={!all(strange)}
          else={
            // For one alone that is asked under its letter.
            <If when={props.picked}>
              <Act
                icon="user-round-check"
                label={t("screener.welcome")}
                shortcut={keyOf("welcome")}
                onPress={() => welcome(them())}
              />
              <Act icon="ban" label={t("screener.block")} shortcut={keyOf("block")} onPress={() => block(them())} />
            </If>
          }
        >
          <If when={!all(filed)} else={<Act icon="inbox" label={t("act.inbox")} onPress={() => toInbox(them())} />}>
            <Act
              icon="check"
              iconClass="tint-done"
              label={t("act.done")}
              tip={t("act.done.tip")}
              shortcut={keyOf("done")}
              onPress={() => finish(them())}
            />
          </If>
        </If>
      </If>
      {/* Of what the user sent themselves, only an answer can be waited for. */}
      <If when={defers(them()) && (!sent() || all(awaits))}>
        <Later them={them()} />
      </If>
      <If when={them().some(keeps)}>
        <Act
          icon={pinned() ? "pinned" : "pin"}
          iconClass={pinned() ? "tint-pin" : undefined}
          label={t(pinned() ? "act.unpin" : "act.pin")}
          shortcut={keyOf("pin")}
          onPress={() => togglePin(them())}
        />
      </If>
      <If when={!all(({ place }) => place === "trash")}>
        <Act icon="trash-2" label={t("act.trash")} shortcut={keyOf("trash")} onPress={() => trash(them())} />
      </If>
      <If when={readable(them())}>
        <MenuButton items={() => askItems(them())}>
          {(open) => <Act icon="bot" label={t("ask")} on={open()} />}
        </MenuButton>
      </If>
      <MenuButton items={() => threadItems(them(), { reading: props.picked ? undefined : at, rest: true })}>
        {(open) => <Act ref={(view) => (more = view)} icon="ellipsis" label={t("act.more")} on={open()} />}
      </MenuButton>
    </View>
  );
}

function Act(props: {
  ref?: (view: ViewRef) => void;
  icon: IconName;
  iconClass?: string;
  label: string;
  /** What there is to know about it. */
  tip?: string;
  shortcut?: string;
  on?: boolean;
  onPress?: () => void;
}) {
  return (
    <View
      ref={props.ref}
      role="button"
      accessibilityLabel={props.label}
      tooltip={<Tip label={props.tip ?? props.label} shortcut={props.shortcut} />}
      onPress={props.onPress}
      class={`h-[34px] w-10 items-center justify-center rounded-full transition-colors duration-120 hover:bg-hover active:bg-press ${props.on ? "bg-press" : ""} ${focus}`}
    >
      <Icon name={props.icon} class={`size-[17px] ${props.iconClass ?? "tint-foreground"}`} />
    </View>
  );
}

/** Puts letters off. The question till when hangs from here, whoever asks it. */
function Later(props: { them: Thread[] }) {
  const { window } = Here();
  const name = () => buttonFor(props.them);
  let button!: ViewRef;
  effect(() => stand(name(), button, window));
  return (
    <Act
      ref={(view) => (button = view)}
      icon="alarm-clock"
      label={t(laterName(props.them))}
      shortcut={keyOf("later")}
      on={asking() !== null && asking()!.by === button}
      onPress={() => askLater(props.them, name(), window)}
    />
  );
}

/** Leaves the list that a letter came by, if a machine sent it and names a way. The small one stands in a line of text. */
export function Leave(props: { of: Open; small?: boolean }) {
  const list = () => props.of.messages.findLast(leavable);
  const left = () => props.of.activity.some(({ verb }) => verb === "unsubscribe");
  return (
    <If when={list()}>
      {(message) => (
        <If
          when={!left()}
          else={<Text class={`text-sm text-muted-foreground ${props.small ? "" : "px-2"}`}>{t("unsubscribed")}</Text>}
        >
          <Button
            kind="quiet"
            icon="mail-x"
            label={t("act.unsubscribe")}
            small={props.small}
            onPress={() => void unsubscribe(message())}
            class={props.small ? "-my-1 -mr-3 -ml-2.5" : "min-h-[34px] px-3"}
          />
        </If>
      )}
    </If>
  );
}

/** Leads to the files of a conversation, if it has any and more than one letter. The small one stands in a line of text. */
export const Enclosed = (props: { of: Open; small?: boolean }) => (
  <If when={filesOf(props.of).length}>{(count) => <Files count={count()} small={props.small} />}</If>
);

function Files(props: { count: number; small?: boolean }) {
  const at = Here();
  let button!: ViewRef;
  effect(() => stand(FILES, button, at.window));
  return (
    <Button
      ref={(view) => (button = view)}
      kind="quiet"
      icon="paperclip"
      label={t(props.count === 1 ? "files.one" : "files.some", { count: props.count })}
      small={props.small}
      onPress={() => askFiles(at)}
      class={props.small ? "-my-1 -mr-3 -ml-2.5" : "min-h-[34px] px-3"}
    />
  );
}

/** What there is to do about the one letter that is open, and not about most others. */
export function One() {
  const at = Here();
  const thread = () => at.open()?.thread;
  return (
    <>
      <If when={thread()?.muted}>
        <IconButton
          icon="bell-off"
          iconClass="tint-primary"
          label={t("act.unmute")}
          onPress={() => toggleMute([thread()!])}
        />
      </If>
      <If when={at.open()}>
        {(open) => (
          <>
            <Leave of={open()} />
            <Enclosed of={open()} />
          </>
        )}
      </If>
      {/* What the user looks for in all mail stands in this letter. */}
      <If when={at === MAIN ? ahead() : 0}>
        {(count) => (
          <Button
            kind="quiet"
            icon="text-search"
            label={t("find.here", { count: count() })}
            shortcut={keysOf("search")[0] ?? undefined}
            onPress={findHere}
            class="min-h-[34px] px-3"
          />
        )}
      </If>
    </>
  );
}
