import { batch, Overlay, signal, Text, View } from "nsh";
import { Toast as Base, type ToastEntry, ToastManager, ToastStack } from "nsh/base";
import { Icon } from "./Icon";

type Said = { text: string; action?: { label: string; run: () => void }; bad?: boolean };

const manager = new ToastManager();
/** What each toast says and does; the manager only keeps the time. */
const said = new Map<string, Said>();
const shown = signal<ToastEntry[]>([]);
const expanded = signal(false);
const sync = () => shown.set(manager.visible(3));
let timer: ReturnType<typeof setInterval> | undefined;

function show(what: Said, timeout: number) {
  const id = crypto.randomUUID();
  said.set(id, what);
  manager.push(id, null, { timeout });
  sync();
  // The clock runs only while there is something to take away.
  timer ??= setInterval(() => {
    if (manager.advance(expanded()).changed) sync();
    if (!shown().length) {
      said.clear();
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

/** Says what the user waits for, once that takes longer than a moment. */
export async function meanwhile<T>(text: string, work: Promise<T>) {
  let hide: (() => void) | undefined;
  const late = setTimeout(() => (hide = toast(text, undefined, 3_600_000)), 500);
  try {
    return await work;
  } finally {
    clearTimeout(late);
    hide?.();
  }
}

/** Says what could not be done. */
export const complain = (text: string) => show({ text, bad: true }, 8000);

/** Where toasts show; the window of a letter only shows what went wrong. */
export function Toaster(props: { class: string; onlyBad?: boolean }) {
  const entries = () => shown().filter((entry) => !props.onlyBad || said.get(entry.id)?.bad);
  return (
    // Only the toasts themselves are in the way of what is under them.
    <Overlay class={`pointer-events-box-none items-center ${props.class}`}>
      <ToastStack
        placement="bottomCenter"
        class="pointer-events-box-none w-full"
        onExpandedChange={(e) => expanded.set(e.expanded)}
        onCancel={() => {
          const newest = shown().findLast((entry) => entry.status !== "ending");
          if (newest) hide(newest.id);
        }}
      >
        <Each of={entries()} key={(entry: ToastEntry) => entry.id}>
          {(entry) => {
            const { text, action, bad } = said.get(entry().id)!;
            return (
              <Base
                transitionStatus={entry().status}
                accessibilityLabel={text}
                onDismissRequest={() => hide(entry().id)}
                class="min-h-10 flex-row items-center gap-2.5 self-center rounded-[12px] bg-popover-solid py-1.5 pl-3.5 pr-1.5 shadow-xl ring-1 ring-border transition-all duration-240 ease-out"
                startingClass="opacity-0 translate-y-3"
                endingClass="opacity-0 scale-[0.97]"
              >
                <If when={bad}>
                  <Icon name="circle-alert" class="tint-destructive" />
                </If>
                <Text class="shrink py-1 text-sm text-popover-foreground">{text}</Text>
                <If when={action} else={<View class="w-2" />}>
                  <View
                    role="button"
                    accessibilityLabel={action!.label}
                    onPress={() =>
                      batch(() => {
                        action!.run();
                        hide(entry().id);
                      })
                    }
                    class="h-7 justify-center rounded-[8px] px-2.5 hover:bg-hover active:bg-press"
                  >
                    <Text class="text-sm font-medium text-primary">{action!.label}</Text>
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
