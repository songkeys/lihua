import { effect, Text, View, type ViewRef } from "nsh";
import { titleBar } from "nsh/desktop";
import { t } from "nsh/i18n";
import { askItems, readable } from "../src/assistants";
import { desk, TOP } from "../src/desk";
import { MORE } from "../src/folders";
import { askLater, asking, buttonFor, laterName, stand } from "../src/later";
import { forward, onDesk } from "../src/letters";
import {
  awaits,
  block,
  conversation,
  defers,
  filed,
  finish,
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
import { threadItems } from "../src/menus";
import type { Thread } from "../src/native";
import { unsubscribe } from "../src/reader";
import { keyOf } from "../src/shortcuts";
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

/** What is done with letters most often, and at its end a menu with the rest. */
function Acts() {
  const all = (are: (one: Thread) => boolean) => inHand().length > 0 && inHand().every(are);
  const pinned = () => all((one) => one.pinned);
  let more!: ViewRef;
  effect(() => stand(MORE, more));
  return (
    <View class="flex-row items-center rounded-full bg-glass ring-1 ring-border">
      <If
        when={!outgoing() || picks().length}
        else={
          <Act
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
                icon="user-round-check"
                label={t("screener.welcome")}
                shortcut={keyOf("welcome")}
                onPress={() => welcome()}
              />
              <Act icon="ban" label={t("screener.block")} shortcut={keyOf("block")} onPress={() => block()} />
            </If>
          }
        >
          <If when={!all(filed)} else={<Act icon="inbox" label={t("act.inbox")} onPress={() => toInbox()} />}>
            <Act
              icon="check"
              iconClass="tint-done"
              label={t("act.done")}
              tip={t("act.done.tip")}
              shortcut={keyOf("done")}
              onPress={() => finish()}
            />
          </If>
        </If>
      </If>
      {/* Of what the user sent themselves, only an answer can be waited for. */}
      <If when={defers(inHand()) && (!outgoing() || picks().length || all(awaits))}>
        <Later />
      </If>
      <If when={inHand().some(keeps)}>
        <Act
          icon={pinned() ? "pinned" : "pin"}
          iconClass={pinned() ? "tint-pin" : undefined}
          label={t(pinned() ? "act.unpin" : "act.pin")}
          shortcut={keyOf("pin")}
          onPress={() => togglePin()}
        />
      </If>
      <If when={!all(({ place }) => place === "trash")}>
        <Act icon="trash-2" label={t("act.trash")} shortcut={keyOf("trash")} onPress={() => trash()} />
      </If>
      <If when={readable(inHand())}>
        <MenuButton items={() => askItems(inHand())}>
          {(open) => <Act icon="bot" label={t("ask")} on={open()} />}
        </MenuButton>
      </If>
      <MenuButton items={() => threadItems(inHand(), { reading: !picks().length, rest: true })}>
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
function Later() {
  let button!: ViewRef;
  effect(() => stand(buttonFor(inHand()), button));
  return (
    <Act
      ref={(view) => (button = view)}
      icon="alarm-clock"
      label={t(laterName(inHand()))}
      shortcut={keyOf("later")}
      on={asking() !== null && asking()!.by === button}
      onPress={() => askLater(inHand(), buttonFor(inHand()))}
    />
  );
}

/** What there is to do about the one letter that is open, and not about most others. */
function One() {
  const thread = () => conversation()?.thread;
  const list = () => conversation()?.messages.findLast((one) => one.kind === "newsletter" && one.unsubscribe);
  const left = () => conversation()?.activity.some(({ verb }) => verb === "unsubscribe");
  return (
    <>
      <If when={thread()?.muted}>
        <IconButton icon="bell-off" iconClass="tint-primary" label={t("act.unmute")} onPress={() => toggleMute()} />
      </If>
      <If when={list()}>
        {(message) => (
          <If when={!left()} else={<Text class="px-2 text-sm text-muted-foreground">{t("unsubscribed")}</Text>}>
            <Button
              kind="quiet"
              icon="mail-x"
              label={t("act.unsubscribe")}
              onPress={() => void unsubscribe(message())}
              class="min-h-[34px] px-3"
            />
          </If>
        )}
      </If>
    </>
  );
}
