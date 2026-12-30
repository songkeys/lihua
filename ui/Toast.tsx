import { batch, effect, Overlay, signal, Text, View, type ViewStyle } from "nsh";
import { Toast as Base, type ToastEntry, ToastManager, ToastStack } from "nsh/base";
import { focus } from "./focus";
import { Icon } from "./Icon";

type Said = {
  /** What it says. One that counts something down says so anew every second. */
  text: string | (() => string);
  action?: { label: string; run: () => void };
  bad?: boolean;
};

const manager = new ToastManager();
/** What each toast says and does; the manager only keeps the time. */
const said = new Map<string, Said>();
const shown = signal<ToastEntry[]>([]);
const expanded = signal(false);
/** Whether something is said now, for what lies under it to give way. */
export const saying = () => shown().some(({ status }) => status !== "ending");
/** One at a time: what was said last is what counts. */
const sync = () => shown.set(manager.visible(1));
let timer: ReturnType<typeof setInterval> | undefined;

function show(what: Said, timeout: number) {
  const id = crypto.randomUUID();
  manager.dismissAll();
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
export const toast = (text: Said["text"], action?: Said["action"], timeout = 6000) => show({ text, action }, timeout);

/** Does what takes a while. What goes wrong is said, and then there is no answer. */
export async function trying<T>(work: () => Promise<T>) {
  try {
    return await work();
  } catch (error) {
    complain((error as Error).message);
  }
}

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
export const complain = (text: string, action?: Said["action"]) => show({ text, action, bad: true }, 10_000);

/** Where toasts show; the window of a letter only shows what went wrong. */
export function Toaster(props: { class?: string; style?: ViewStyle; onlyBad?: boolean }) {
  const entries = () => shown().filter((entry) => !props.onlyBad || said.get(entry.id)?.bad);
  return (
    // Only the toasts themselves are in the way of what is under them.
    <Overlay class={`pointer-events-box-none items-center ${props.class ?? ""}`} style={props.style}>
      <ToastStack
        placement="bottomCenter"
        class="pointer-events-box-none w-full"
        onExpandedChange={(e) => expanded.set(e.expanded)}
        closeOnEscape={false}
      >
        <Each of={entries()} key={(entry: ToastEntry) => entry.id}>
          {(entry) => <Note entry={entry()} />}
        </Each>
      </ToastStack>
    </Overlay>
  );
}

/** Ink with paper-coloured words, so that it is told from the paper it may hang over. */
function Note(props: { entry: ToastEntry }) {
  const { id } = props.entry;
  const { text, action, bad } = said.get(id)!;
  const words = signal(typeof text === "string" ? text : text());
  effect(() => {
    if (typeof text === "string") return;
    const timer = setInterval(() => words.set(text()), 250);
    return () => clearInterval(timer);
  });
  return (
    <Base
      transitionStatus={props.entry.status}
      accessibilityLabel={words()}
      role="status"
      onDismissRequest={() => hide(id)}
      class="min-h-10 max-w-full flex-row items-center gap-1.5 self-center rounded-[20px] bg-note py-1 pr-1 pl-[18px] shadow-lg transition-all duration-240 ease-out"
      startingClass="translate-y-3 opacity-0"
      endingClass="opacity-0 scale-[0.97] duration-160"
    >
      <If when={bad}>
        <Icon name="circle-alert" class="tint-note-bad" />
      </If>
      <Text class="shrink py-1.5 text-sm text-pretty text-note-foreground" style={{ fontVariant: ["tabular-nums"] }}>
        {/* An address that is too long for its line goes on after the @. */}
        {words().replace("@", "@\u200b")}
      </Text>
      <If when={action} else={<View class="w-3" />}>
        <View
          role="button"
          accessibilityLabel={action!.label}
          onPress={() =>
            batch(() => {
              action!.run();
              hide(id);
            })
          }
          class={`min-h-8 justify-center rounded-full px-3 transition-colors duration-120 hover:bg-note-foreground/12 active:bg-note-foreground/20 ${focus}`}
        >
          <Text class="text-sm font-semibold text-note-action">{action!.label}</Text>
        </View>
      </If>
    </Base>
  );
}
