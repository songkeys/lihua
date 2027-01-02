import { batch, Overlay, platform, safeArea, Text, View } from "nsh";
import { Toast, type ToastEntry, ToastStack } from "nsh/base";
import { t } from "nsh/i18n";
import { notices } from "../src/alerts";
import { desk, small } from "../src/desk";
import { turnTo } from "../src/links";
import { deal } from "../src/ways";
import { aloud } from "../src/text";
import { windowHere } from "../src/windows";
import { Button } from "../ui/Button";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import { touch } from "../ui/touch";
import { Code } from "./rows";
import { Sign } from "./Sign";

/**
 * Tells of mail that came while the user is in Lihua, at the top right, as the system does while they are elsewhere. It
 * stays clear of the buttons that a window has there, and where there is little room it is as wide as a letter.
 */
export function Notices() {
  const window = windowHere();
  const here = () => notices.shown().filter(({ id }) => notices.of(id).window === window);
  /** Whether it lies under another one. As long as the pointer is not there, only its edge shows. */
  const under = ({ id, status }: ToastEntry) =>
    !notices.held() && status !== "ending" && id !== here().findLast((one) => one.status !== "ending")?.id;
  const place = () => {
    const { left, width } = desk().room;
    if (small()) return { top: safeArea().top + 6, left, width };
    return { top: touch ? safeArea().top + 6 : platform.os === "macos" ? 10 : 56, right: 12, width: 352 };
  };
  return (
    <Overlay class="pointer-events-box-none" style={place()}>
      <ToastStack
        placement={small() ? "topCenter" : "topRight"}
        class="pointer-events-box-none w-full"
        onExpandedChange={(e) => notices.held.set(e.expanded)}
        closeOnEscape={false}
      >
        <Each of={here()} key={(entry: ToastEntry) => entry.id}>
          {(entry) => <Notice entry={entry()} under={under(entry())} />}
        </Each>
      </ToastStack>
    </Overlay>
  );
}

function Notice(props: { entry: ToastEntry; under: boolean }) {
  const { id } = props.entry;
  const { thread, title, subject, text, buttons } = notices.of(id);
  const hide = () => notices.hide(id);
  const then = (go: () => void) => () =>
    batch(() => {
      hide();
      go();
    });
  return (
    <Toast
      transitionStatus={props.entry.status}
      accessibilityLabel={aloud(title, subject, text)}
      role="status"
      swipeDirection={small() ? "up" : "right"}
      onDismissRequest={hide}
      class="group w-full transition-all duration-240 ease-out"
      startingClass={small() ? "-translate-y-6 opacity-0" : "translate-x-8 opacity-0"}
      endingClass="opacity-0 scale-[0.97] duration-160"
    >
      <View
        role="button"
        accessibilityLabel={aloud(title, subject, text)}
        onPress={then(() => turnTo(thread.id))}
        class={`rounded-[16px] bg-popover-solid py-3 pr-4 pl-3 shadow-2xl ring-1 ring-input ${focus}`}
      >
        <View class={`flex-row gap-3 transition-opacity duration-240 ${props.under ? "opacity-0" : ""}`}>
          <Sign thread={thread} size={36} />
          <View class="min-w-0 flex-1">
            <Text class="truncate text-small text-muted-foreground">{title}</Text>
            <Text class="truncate text-sm font-semibold text-foreground">{subject}</Text>
            <If when={thread.code} else={<Text class="line-clamp-2 text-small text-aside">{text}</Text>}>
              <View class="flex-row pt-1.5">
                <Code thread={thread} />
              </View>
            </If>
            <If when={!thread.code}>
              <View class="flex-row flex-wrap gap-1.5 pt-2">
                <Each of={buttons} key={({ id }) => id}>
                  {(one) => (
                    <Button small label={one().label} of={subject} onPress={then(() => deal(thread.id, one().id))} />
                  )}
                </Each>
              </View>
            </If>
          </View>
        </View>
      </View>
      <If when={!touch}>
        <View
          role="button"
          accessibilityLabel={t("close")}
          onPress={hide}
          class={`absolute -top-1.5 -left-1.5 hidden size-6 items-center justify-center rounded-full bg-popover-solid shadow-md ring-1 ring-input group-hover:flex hover:bg-hover ${focus}`}
        >
          <Icon name="x" class="size-3" />
        </View>
      </If>
    </Toast>
  );
}
