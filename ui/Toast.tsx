import { batch, Overlay, signal, Text, View } from "nsh";
import { Toast as Base, type ToastEntry, ToastManager, ToastStack } from "nsh/base";
import { Icon } from "./Icon";

type Said = { text: string; action?: { label: string; run: () => void }; bad?: boolean };

const manager = new ToastManager();
const shown = signal<ToastEntry[]>([]);
const expanded = signal(false);
const sync = () => shown.set(manager.visible(3));
let timer: ReturnType<typeof setInterval> | undefined;

function show(said: Said, timeout: number) {
  const id = crypto.randomUUID();
  manager.push(id, said, { timeout });
  sync();
  // The clock runs only while there is something to take away.
  timer ??= setInterval(() => {
    if (manager.advance(expanded()).changed) sync();
    if (!shown().length) {
      clearInterval(timer);
      timer = undefined;
    }
  }, 50);
  return () => hide(id);
}

function hide(id: string) {
  manager.dismiss(id);
  sync();
}

/** Says what was done, with a way back. Returns a function that takes it away. */
export const toast = (text: string, action?: Said["action"], timeout = 6000) => show({ text, action }, timeout);

/** Says what could not be done. */
export const complain = (text: string) => show({ text, bad: true }, 8000);

export function Toaster() {
  return (
    <Overlay class="inset-x-0 bottom-0 items-center p-5">
      <ToastStack
        placement="bottomCenter"
        class="w-[380px]"
        onExpandedChange={(e) => expanded.set(e.expanded)}
        onCancel={() => {
          const newest = shown().findLast((entry) => entry.status !== "ending");
          if (newest) hide(newest.id);
        }}
      >
        <Each of={shown()} key={(entry: ToastEntry) => entry.id}>
          {(entry) => {
            const said = () => entry().value as Said;
            return (
              <Base
                transitionStatus={entry().status}
                accessibilityLabel={said().text}
                onDismissRequest={() => hide(entry().id)}
                class="min-h-10 flex-row items-center gap-2.5 self-center rounded-[12px] bg-popover-solid py-1.5 pl-3.5 pr-1.5 shadow-xl ring-1 ring-border transition-all duration-240 ease-out"
                startingClass="opacity-0 translate-y-3"
                endingClass="opacity-0 scale-[0.97]"
              >
                <If when={said().bad}>
                  <Icon name="circle-alert" class="tint-destructive" />
                </If>
                <Text class="shrink py-1 text-sm text-popover-foreground">{said().text}</Text>
                <If when={said().action} else={<View class="w-2" />}>
                  <View
                    role="button"
                    accessibilityLabel={said().action!.label}
                    onPress={() =>
                      batch(() => {
                        said().action!.run();
                        hide(entry().id);
                      })
                    }
                    class="h-7 justify-center rounded-[8px] px-2.5 hover:bg-hover active:bg-press"
                  >
                    <Text class="text-sm font-medium text-primary">{said().action!.label}</Text>
                  </View>
                </If>
              </Base>
            );
          }}
        </Each>
      </ToastStack>
    </Overlay>
  );
}
