import {
  type AnimatedValue,
  cleanup,
  computed,
  createAnimatedValue,
  effect,
  Image,
  keymap,
  linkedSignal,
  type PanEvent,
  type PixelSize,
  type PressEvent,
  reduceMotion,
  Scroll,
  type ScrollRef,
  type Signal,
  signal,
  Text,
  untracked,
  View,
  type ViewRef,
} from "nsh";
import { Dialog } from "nsh/base";
import { t } from "nsh/i18n";
import { small, under } from "../src/desk";
import { saves } from "../src/files";
import { Here } from "../src/mail";
import {
  copyPicture,
  look,
  type Look,
  looking,
  openPicture,
  type Picture,
  pictureItems,
  type Place,
  putBack,
  savePicture,
  sharePicture,
  shownFrom,
  taken,
} from "../src/pictures";
import { sizeHere, windowHere } from "../src/windows";
import { IconButton } from "../ui/Button";
import type { IconName } from "../ui/icons";
import { closeMenu, menuAt, menuOpen, PointerMenu } from "../ui/Menu";
import { Toaster } from "../ui/Toast";
import { touch } from "../ui/touch";
import { through } from "./flight";
import { bring, settle } from "./motion";

/** What stays dark around a picture at least. Under it lies what can be done with it. */
const around = () => (small() ? { x: 0, y: BAR + foot() + 8 } : { x: 56, y: 72 });
const BAR = 44;
const foot = () => Math.max(16, under());

/** A picture out of its letter in this window, in the dark, and those beside it there. */
export function Viewer() {
  const here = windowHere();
  const it = () => (looking()?.window === here ? looking() : null);
  cleanup(() => here !== "main" && untracked(it) && look(null));
  return (
    <Dialog
      open={it() !== null}
      animation="none"
      // It has a way to go first.
      closeOnEscape={false}
      onCancel={putBack}
      autoFocus={false}
      accessibilityLabel={t("picture")}
      statusBar={{ foreground: "light" }}
      android={{ statusBarTranslucent: true }}
      class="absolute inset-0"
    >
      <Each of={it() ? [it()!] : []}>{(look) => <Row look={look()} />}</Each>
    </Dialog>
  );
}

/** Goes back with the picture, or is back at once for whoever wants less to move. */
const home = (value: AnimatedValue) =>
  reduceMotion() ? value.set(0) : value.timing(0, { duration: 260, easing: [0.3, 0, 0.1, 1] });

function Row(props: { look: Look }) {
  const { all, at: first, window } = props.look;
  const last = all.length - 1;
  const at = signal(first);
  const picture = () => all[at()];
  const room = sizeHere();
  const width = () => room().width;
  const dark = createAnimatedValue(0);
  effect(() => (taken(window) ? bring(dark, 1, settle) : void home(dark)));

  /** How far a finger has pulled it up or down. Pulled away it is put back from there. */
  const pull = createAnimatedValue(0);
  const letGo = ({ translation, velocity }: PanEvent) => {
    if (Math.abs(translation.y) > FAR / 4 || Math.abs(velocity.y) > 900) putBack();
    else bring(pull, 0, { ...settle, velocity: velocity.y });
  };

  let row!: ScrollRef;
  const near = (index: number) => Math.max(0, Math.min(index, last));
  /** Where the keys have got to, while the row is still on its way there. */
  let to = first;
  const go = (by: number) => {
    to = near(to + by);
    row.scrollTo({ x: to * width(), animated: !reduceMotion() });
  };
  effect(() => {
    const x = width() * untracked(at);
    row?.scrollTo({ x, animated: false });
  });
  /** One that is seen closer is moved about itself. The next one is seen whole again. */
  const closer = linkedSignal(() => (at(), false));

  let share: ViewRef | undefined;
  const send = () => void sharePicture(picture(), share);
  const copied = signal(false);
  const copy = async () => {
    if (!(await copyPicture(picture()))) return;
    copied.set(true);
    setTimeout(() => copied.set(false), 1600);
  };
  const keys = {
    left: () => go(-1),
    right: () => go(1),
    space: putBack,
    escape: () => (menuOpen() ? closeMenu() : putBack()),
    "mod+c": () => void copy(),
    "mod+s": () => (saves ? void savePicture(picture()) : send()),
  };
  keymap.bind(keys, { when: "always", overFocused: true });

  return (
    <>
      <View class="absolute inset-0 bg-night" style={{ opacity: dark.mul(pull.interpolate(pulled(FAR, 0.35))) }} />
      <Scroll
        ref={row}
        horizontal
        pagingEnabled
        scrollbar={false}
        scrollable={last > 0 && !closer()}
        contentOffset={{ x: first * untracked(width), y: 0 }}
        onScroll={({ offset }) => at.set(near(Math.round(offset.x / width())))}
        onScrollEnd={() => (to = at())}
        class="absolute inset-0"
      >
        <Each of={all}>
          {(one, index) => (
            <View
              class="h-full"
              style={{ width: width() }}
              onPress={putBack}
              pan={touch && !closer() ? { y: pull } : undefined}
              panActivation={touch && !closer() ? { activeOffsetY: 10, failOffsetX: 10 } : undefined}
              onPanEnd={touch && !closer() ? letGo : undefined}
            >
              <If when={Math.abs(index() - at()) < 2}>
                <Sheet
                  window={window}
                  picture={one()}
                  first={index() === first}
                  here={index() === at()}
                  dark={dark}
                  pull={pull}
                  closer={closer}
                />
              </If>
            </View>
          )}
        </Each>
      </Scroll>
      <View
        class={`absolute inset-x-0 items-center ${touch && closer() ? "pointer-events-none" : "pointer-events-box-none"}`}
        style={{ bottom: foot(), opacity: dark.mul(pull.interpolate(pulled(FAR / 4, 0))) }}
      >
        <View
          class={`flex-row items-center gap-0.5 rounded-full bg-night-high px-1 ring-1 ring-night-ink/12 transition-opacity duration-160 ${touch && closer() ? "opacity-0" : ""}`}
          style={{ height: BAR }}
        >
          <If when={last}>
            <If when={!touch}>
              <Tool
                icon="chevron-left"
                does="picture.previous"
                shortcut="left"
                disabled={!at()}
                onPress={() => go(-1)}
              />
            </If>
            <Text class="min-w-11 px-1 text-center text-sm text-night-ink" style={{ fontVariant: ["tabular-nums"] }}>
              {`${at() + 1} / ${last + 1}`}
            </Text>
            <If when={!touch}>
              <Tool
                icon="chevron-right"
                does="picture.next"
                shortcut="right"
                disabled={at() === last}
                onPress={() => go(1)}
              />
            </If>
            <Rule />
          </If>
          <Tool
            icon={copied() ? "check" : "copy"}
            does={copied() ? "said.copied.quietly" : "picture.copy"}
            shortcut="mod+c"
            onPress={() => void copy()}
          />
          <If when={saves}>
            <Tool icon="download" does="picture.save" shortcut="mod+s" onPress={() => void savePicture(picture())} />
          </If>
          <If
            when={touch}
            else={<Tool icon="external-link" does="picture.open" onPress={() => void openPicture(picture())} />}
          >
            <Tool ref={(view) => (share = view)} icon="share" does="picture.share" onPress={send} />
          </If>
          <Rule />
          <Tool icon="x" does="picture.back" shortcut="escape" onPress={putBack} />
        </View>
      </View>
      <Toaster onlyBad class="inset-x-0 bottom-20 px-6" />
      <PointerMenu over="picture" />
    </>
  );
}

/** So far a finger has to pull for a picture to be as good as gone. */
const FAR = 400;
/** What goes from 1 to `least` as it is pulled `far`, up or down. */
const pulled = (far: number, least: number) => ({ inputRange: [-far, 0, far], outputRange: [least, 1, least] });

const Rule = () => <View class="mx-1.5 h-4 w-px bg-night-ink/20" />;

const Tool = (props: {
  ref?: (view: ViewRef) => void;
  icon: IconName;
  does: Parameters<typeof t>[0];
  shortcut?: string;
  disabled?: boolean;
  onPress: () => void;
}) => (
  <IconButton
    ref={props.ref}
    icon={props.icon}
    label={t(props.does)}
    shortcut={props.shortcut}
    disabled={props.disabled}
    onPress={props.onPress}
    iconClass="tint-night-ink"
    class="hover:bg-night-ink/10 active:bg-night-ink/16"
  />
);

type SheetProps = {
  window: string;
  picture: Picture;
  /** It comes out of its letter. The others are there already. */
  first: boolean;
  here: boolean;
  dark: AnimatedValue;
  pull: AnimatedValue;
  /** Whether the one that is here is seen closer. */
  closer: Signal<boolean>;
};

/** What there is to know of a picture before it is shown: also where it lies in its letter, if one sees that. */
type Known = { src: string; size: PixelSize; place: Place | undefined };

/** One of the pictures, once it is here. */
function Sheet(props: SheetProps) {
  const { picture, window } = props;
  const known = signal<Known | null>(null);
  const failed = signal(false);
  const late = signal(false);
  setTimeout(() => late.set(true), 500);
  async function fetch() {
    const [src, place] = await Promise.all([shownFrom(picture), picture.place()]);
    known.set({ src, place, size: await Image.getSize(src) });
  }
  fetch().catch(() => failed.set(true));
  // A picture sees to its way back itself. Without one there is only the dark to wait for.
  effect(() => {
    if (!taken(window) && props.here && !untracked(known)) void untracked(leave);
  });
  async function leave() {
    await home(props.dark);
    if (!taken(window)) look(null);
  }
  return (
    <If
      when={known()}
      else={
        <If when={failed() || late()}>
          <Text role="alert" class="m-auto max-w-80 text-center text-sm text-night-ink/80">
            {t(failed() ? "picture.lost" : "picture.coming")}
          </Text>
        </If>
      }
    >
      {(known) => <Print {...props} known={known()} />}
    </If>
  );
}

/** The picture itself. It is seen closer where it is pressed, or pinched. */
function Print(props: SheetProps & { known: Known }) {
  const { picture, known, window } = props;
  const { src, size } = known;
  const at = Here();
  const room = sizeHere();
  const there = signal(known.place);

  /** As large as the window has room for, but no larger than it is or than its letter shows it. */
  const box = computed(() => {
    const { width, height } = room();
    const most = Math.max(1, (known.place?.width ?? 0) / size.width);
    const { x, y } = around();
    const scale = Math.min((width - 2 * x) / size.width, (height - 2 * y) / size.height, most);
    return { width: size.width * scale, height: size.height * scale };
  });

  let lens: ScrollRef | undefined;
  const out = createAnimatedValue(untracked(() => props.first && taken(window)) ? 0 : 1);
  const ready = signal(false);
  const start = () => {
    ready.set(true);
    bring(out, 1, settle);
  };
  effect(() => {
    if (!taken(window) && props.here) void untracked(back);
  });
  async function back() {
    const place = await picture.place();
    const middle = place && place.y + place.height / 2;
    there.set(middle && middle > at.desk().top && middle < room().height ? place : undefined);
    lens?.zoomTo({ scale: 1, animated: !reduceMotion() });
    if (there()) void home(props.pull);
    await home(out);
    if (!taken(window)) look(null);
  }

  /**
   * It goes from where it lies to the middle of the window. A letter shows only a part of some, and what that leaves out
   * opens up on the way. Close to its letter it is about to be one with it, which has other corners.
   */
  const way = () => {
    const from = there();
    if (!from) return { frame: { opacity: props.dark }, inside: {} };
    const { width, height } = box();
    const all = room();
    const by = (at: (t: number) => number) => out.interpolate(through(1, at));
    const growing = (start: number) => (t: number) => start + (1 - start) * t;
    const [x, y] = [growing(from.width / width), growing(from.height / height)];
    const whole = growing(Math.max(x(0), y(0)));
    return {
      frame: {
        opacity: by((t) => Math.min(1, 8 * t)),
        transform: [
          { translateX: by((t) => (1 - t) * (from.x + (from.width - all.width) / 2)) },
          { translateY: by((t) => (1 - t) * (from.y + (from.height - all.height) / 2)) },
          { scaleX: by(x) },
          { scaleY: by(y) },
        ],
      },
      inside: { transform: [{ scaleX: by((t) => whole(t) / x(t)) }, { scaleY: by((t) => whole(t) / y(t)) }] },
    };
  };

  const { closer } = props;
  effect(() => {
    if (!props.here) untracked(() => lens?.zoomTo({ scale: 1, animated: false }));
  });
  /** How much larger it can be before one sees its dots. */
  const deep = () => size.width / box().width;
  const press = ({ position, clickCount }: PressEvent) => {
    // The second press of two comes from habit.
    if (clickCount > 1) return;
    const scale = closer() ? 1 : Math.max(2, Math.min(deep(), 4));
    lens!.zoomTo({ scale, ...position, animated: !reduceMotion() });
  };

  return (
    <Scroll
      ref={(view) => (lens = view)}
      maximumZoomScale={Math.max(4, 2 * deep())}
      centerContent
      scrollbar={false}
      // Until then a finger moves the picture itself.
      scrollable={!touch || closer()}
      onScroll={({ zoomScale }) => props.here && closer.set(zoomScale > 1.01)}
      class="absolute inset-0"
      style={{ transform: [{ translateY: props.pull }, { scale: props.pull.interpolate(pulled(FAR, 0.8)) }] }}
    >
      <View
        role="image"
        accessibilityLabel={picture.about || t("picture")}
        onPress={press}
        onContextMenu={(e) => menuAt(e.pagePosition, pictureItems(picture), "picture")}
        // One without a ground of its own was made for paper.
        class={`overflow-hidden rounded-[3px] ${ready() ? "bg-white" : ""}`}
        style={{ ...box(), ...way().frame, cursor: closer() ? "zoom-out" : "zoom-in" }}
      >
        <Image src={src} onLoad={start} class="flex-1 object-fill" style={way().inside} />
      </View>
    </Scroll>
  );
}
