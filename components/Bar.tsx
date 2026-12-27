import { effect, type JSX, Text, View, type ViewRef } from "nsh";
import { titleBar } from "nsh/desktop";
import { t } from "nsh/i18n";
import { desk, TOP } from "../src/desk";
import { askLater, asking, buttonFor, stand } from "../src/later";
import { forward, onDesk } from "../src/letters";
import {
  block,
  conversation,
  filed,
  finish,
  foldersFor,
  inHand,
  keeps,
  letGo,
  outgoing,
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
import { askFolder, FOLDER, threadItems } from "../src/menus";
import type { Thread } from "../src/native";
import { unsubscribe } from "../src/reader";
import { keyOf } from "../src/shortcuts";
import { signingIn } from "../src/signin";
import { Button, IconButton } from "../ui/Button";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { hang } from "../ui/menu";
import { Tip } from "../ui/Tip";

/**
 * What can be done with the open letter, or with all that were picked, always in the same place: over them, in words. It
 * is gone while the user writes something of their own.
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
      <Acts />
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

/** Where a letter can go from here. */
function Acts() {
  const all = (are: (one: Thread) => boolean) => inHand().length > 0 && inHand().every(are);
  return (
    <View class="h-[34px] flex-row items-center rounded-full bg-glass ring-1 ring-border">
      <If
        when={!outgoing() || picks().length}
        else={
          <Act
            first
            icon="forward"
            label={t("act.forward.word")}
            shortcut={keyOf("forward")}
            onPress={() => void forward()}
          />
        }
      >
        <If
          when={!all(strange)}
          else={
            // For one alone that is asked under its letter.
            <If when={picks().length}>
              <Act
                first
                icon="user-round-check"
                label={t("screener.welcome")}
                shortcut={keyOf("welcome")}
                onPress={() => welcome()}
              />
              <Act icon="ban" label={t("screener.block")} shortcut={keyOf("block")} onPress={() => block()} />
            </If>
          }
        >
          <If when={!all(filed)} else={<Act first icon="inbox" label={t("act.inbox")} onPress={() => toInbox()} />}>
            <Act
              first
              icon="check"
              iconClass="tint-done"
              label={t("act.done")}
              tip={t("act.done.tip")}
              shortcut={keyOf("done")}
              onPress={() => finish()}
            />
            <Later />
          </If>
        </If>
      </If>
      <If when={!all(({ place }) => place === "trash")}>
        <Act
          first={all(strange) && !picks().length}
          icon="trash-2"
          label={t("act.trash")}
          shortcut={keyOf("trash")}
          onPress={() => trash()}
        />
      </If>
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
  /** Whether it stands at the beginning, with nothing before it to be kept from. */
  first?: boolean;
  on?: boolean;
  onPress: () => void;
}) {
  return (
    <>
      <If when={!props.first}>
        <View class="h-4 w-px bg-border" />
      </If>
      <View
        ref={props.ref}
        role="button"
        accessibilityLabel={props.label}
        tooltip={<Tip label={props.tip ?? props.label} shortcut={props.shortcut} />}
        onPress={props.onPress}
        class={`h-[34px] flex-row items-center gap-1.5 rounded-full px-3.5 transition-colors duration-120 hover:bg-hover active:bg-press ${props.on ? "bg-press" : ""} ${focus}`}
      >
        <Icon name={props.icon} class={`size-[15px] ${props.iconClass ?? "tint-foreground"}`} />
        <Text class="text-sm font-medium text-foreground">{props.label}</Text>
      </View>
    </>
  );
}

/** Puts letters off. The question till when hangs from here, whoever asks it. */
function Later() {
  let button!: ViewRef;
  effect(() => stand(buttonFor(inHand()), button));
  return (
    <Act
      ref={(view) => (button = view)}
      icon="alarm-clock"
      label={t("act.later")}
      shortcut={keyOf("later")}
      on={asking() !== null && asking()!.by === button}
      onPress={() => askLater(inHand(), buttonFor(inHand()))}
    />
  );
}

/** The user's folders, for the letter to go into one. */
function Folders(props: { of: Thread }) {
  let button!: ViewRef;
  effect(() => stand(FOLDER, button));
  return (
    <IconButton
      ref={(view) => (button = view)}
      icon="folder"
      label={t("act.folder")}
      shortcut={keyOf("folder")}
      onPress={() => askFolder([props.of])}
    />
  );
}

/** What else there is for the one letter that is open: seldom needed, so mostly without a word. */
function One(): JSX.Element {
  let more!: ViewRef;
  const thread = () => conversation()?.thread;
  const list = () => conversation()?.messages.findLast((one) => one.kind === "newsletter" && one.unsubscribe);
  const left = () => conversation()?.activity.some(({ verb }) => verb === "unsubscribe");
  return (
    <>
      <View class="flex-1" />
      <If when={list()}>
        {(message) => (
          <If when={!left()} else={<Text class="px-2 text-sm text-muted-foreground">{t("unsubscribed")}</Text>}>
            <Button
              kind="quiet"
              icon="mail-x"
              label={t("act.unsubscribe")}
              onPress={() => void unsubscribe(message())}
              class="h-[34px] px-3"
            />
          </If>
        )}
      </If>
      <If when={thread()}>
        {(thread) => (
          <View class="flex-row items-center">
            <If when={thread().muted}>
              <IconButton
                icon="bell-off"
                label={t("act.unmute")}
                iconClass="tint-primary"
                onPress={() => toggleMute()}
              />
            </If>
            <If when={!strange(thread()) && foldersFor([thread()]).length}>
              <Folders of={thread()} />
            </If>
            <If when={keeps(thread())}>
              <IconButton
                icon="pin"
                label={t(thread().pinned ? "act.unpin" : "act.pin")}
                shortcut={keyOf("pin")}
                iconClass={thread().pinned ? "tint-pin" : undefined}
                onPress={() => togglePin()}
              />
            </If>
            <IconButton
              ref={(view) => (more = view)}
              icon="ellipsis"
              label={t("act.more")}
              onPress={() => void hang(more, threadItems([thread()], { reading: true }))}
            />
          </View>
        )}
      </If>
    </>
  );
}
