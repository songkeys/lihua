import { computed, createAnimatedValue, effect, reduceMotion, signal, Text, untracked, View } from "nsh";
import { t } from "nsh/i18n";
import { desk } from "../src/desk";
import { OWN } from "../src/faces";
import { caught, conversation, leaving, outgoing, select, spread } from "../src/mail";
import type { Thread } from "../src/native";
import { face, human, moment, others, to } from "../src/text";
import { focus } from "../ui/focus";
import { oneLine } from "../ui/line";
import { flight } from "./flight";
import { settle } from "./motion";
import { lying as shadow, paper, serif } from "./Paper";
import { sliding, tall } from "./pile";
import { read } from "./rows";
import { Paid, Stamp } from "./Stamp";

/** How high each of them is, and how much of it is seen at least under the next. */
const TALL = 188;
const SEEN = 92;
/** Where they lie, seen from the middle in parts of their width, and how far they are turned: laid down one by one. */
const laid = [
  { x: -0.13, turn: -2.6 },
  { x: 0.13, turn: 2 },
  { x: -0.08, turn: -1.4 },
  { x: 0.16, turn: 2.8 },
  { x: -0.03, turn: -0.9 },
];

type Place = { left: number; top: number; width: number; height: number };

/** The letters that were picked, spread over the desk, and those of them that go where they were put. */
export function Picked() {
  /** The letter that was open until then folds up into one of them. */
  let open: { id: string; place: Place } | undefined;
  effect(() => {
    const { letter, top } = desk();
    const { left, width } = letter;
    if (conversation()) open = { id: conversation()!.thread.id, place: { left, top, width, height: tall() } };
  });
  const from = (id: string) => {
    if (open?.id !== id) return undefined;
    const { place } = open;
    open = undefined;
    return place;
  };
  const all = computed(() => {
    const gone = leaving().flatMap(({ thread }) => (thread ? [thread] : []));
    return [...spread().filter(({ id }) => !gone.some((one) => one.id === id)), ...gone];
  });
  return (
    <Each of={all()} key={(thread) => thread.id}>
      {(thread, at) => {
        const place = from(untracked(thread).id);
        return <Small thread={thread()} at={at()} many={all().length} from={place} />;
      }}
    </Each>
  );
}

function Small(props: { thread: Thread; at: number; many: number; from?: Place }) {
  const thread = () => props.thread;
  const { id } = untracked(thread);
  const from = untracked(() => props.from);
  const place = (): Place => {
    const { room, middle, top: from } = desk();
    const width = Math.min(0.72 * room.width, 440);
    const gap = Math.min(SEEN, (room.height - TALL - 24) / Math.max(1, props.many - 1));
    const all = TALL + (props.many - 1) * gap;
    const top = from + Math.max(12, 0.42 * (room.height - all));
    return { left: middle + laid[props.at].x * width - width / 2, top: top + props.at * gap, width, height: TALL };
  };
  const { flying, style } = flight(
    () => id,
    () => ({ x: place().left + place().width / 2, y: place().top + TALL / 2 }),
  );
  /** It comes from the list, where it was picked, or was open. */
  const comes = createAnimatedValue(reduceMotion() ? 1 : 0);
  void comes.spring(1, settle);
  const by = (first: number, last: number) => comes.interpolate({ inputRange: [0, 1], outputRange: [first, last] });
  const shows = (after: number, there: number) =>
    comes.interpolate({ inputRange: [after, there], outputRange: [0, 1], extrapolate: "clamp" });
  const folded = signal(!from);
  const person = () => human(thread().kind);
  return (
    <View
      ref={sliding(() => [folded(), props.at, props.many])}
      class="absolute"
      style={{ ...(folded() ? place() : from), ...(flying() ? style() : {}) }}
      onLayout={() => folded.set(true)}
    >
      <View
        role="button"
        accessibilityLabel={read(thread())}
        onPress={() => select(id)}
        class={`absolute inset-0 overflow-hidden rounded-[8px] ${outgoing() ? paper.blue : paper.white} ${focus}`}
        style={{
          boxShadow: shadow(),
          opacity: from ? 1 : shows(0, 0.25),
          transform: from
            ? [{ rotateZ: by(0, laid[props.at].turn) }]
            : [{ translateX: by(-90, 0) }, { rotateZ: by(3 * laid[props.at].turn, laid[props.at].turn) }],
        }}
      >
        <View class="absolute inset-0 px-7 pt-5" style={{ opacity: from ? shows(0.3, 0.9) : 1 }}>
          <View class="flex-row items-baseline gap-2 pr-16">
            <Text class={`min-w-0 shrink text-sm font-semibold text-foreground ${oneLine}`}>
              {outgoing() ? to(others(thread())) : face(thread())}
            </Text>
            <Text class="shrink-0 text-small text-muted-foreground">{moment(thread().date)}</Text>
          </View>
          <View class="mt-1 pr-16">
            <Text
              class={`text-xl font-semibold tracking-[-0.012em] text-foreground ${person() ? serif : ""} ${oneLine}`}
            >
              {thread().subject || t("draft.untitled")}
            </Text>
          </View>
          <Text
            class={`mt-2.5 text-muted-foreground ${person() ? `${serif} text-base` : "text-sm"}`}
            style={{ maskImage: "linear-gradient(to bottom, black 55%, transparent)", height: 92 }}
          >
            {thread().snippet}
          </Text>
          <If
            when={person() || outgoing()}
            else={
              <Paid
                of={thread().address}
                name={face(thread())}
                doubtful={caught(thread())}
                class="absolute top-4 right-5 size-11"
              />
            }
          >
            <Stamp
              of={outgoing() ? OWN : thread().address}
              name={face(thread())}
              doubtful={caught(thread())}
              class="absolute top-4 right-5 w-11 rotate-3"
            />
          </If>
        </View>
      </View>
    </View>
  );
}
