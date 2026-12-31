import {
  cleanup,
  computed,
  effect,
  fontScale,
  Scroll,
  type ScrollRef,
  setAccessibilityFocus,
  untracked,
  View,
  type ViewRef,
} from "nsh";
import { NavPage } from "nsh/base";
import { Folded, Holes, Lone } from "../components/Answer";
import { Cat } from "../components/Cat";
import { Daylight } from "../components/Daylight";
import { coming } from "../components/motion";
import { lying as shadow, paper } from "../components/Paper";
import { centre, foresee, lies, type Lying, lying, tall, want } from "../components/pile";
import { Contents, Flying, News } from "../components/Reader";
import { desk, EDGE, sides } from "../src/desk";
import { MAIN, next } from "../src/mail";
import { laidOut } from "../src/reader";
import { way } from "./nav";

/** The letter that is open, over all of the window, and what is just being dealt with over the one that follows. */
export function LetterPage() {
  foresee();
  effect(() => {
    const ids = next().map(({ id }) => id);
    // The one that is taken up lay there until now.
    queueMicrotask(() => lies(ids));
  });
  const under = () => desk().top + tall();
  return (
    <NavPage headerVisible={false} {...way}>
      <Daylight at={centre()} clear={false}>
        <Cat
          at={{ x: desk().nap, y: desk().rest }}
          size={desk().cat}
          seen={under() < desk().rest + 0.38 * desk().cat}
          whole={under() < desk().rest + 0.3 * desk().cat}
        />
        <Each of={lying().filter(({ blue }) => !blue)} key={(one) => one.paper ?? one.key}>
          {(one) => (
            <Flying id={one().id} of={one().key} at={centre()} behind={untracked(one).behind} ahead={one().ahead}>
              <If when={one().open} else={<Lone draft={one().draft!} leaves={one().leaves} />}>
                <Sheet one={one()} />
              </If>
            </Flying>
          )}
        </Each>
      </Daylight>
    </NavPage>
  );
}

/** A letter as high as all it says, with the blue sheet that it is answered on at its foot. One scrolls all of it. */
function Sheet(props: { one: Lying }) {
  const open = () => props.one.open!;
  const id = computed(() => open().thread.id);
  /** The letter as long as it is seen. */
  const seen = computed(() => (props.one.ahead ? undefined : id()));
  const arrival = computed(() => (seen() ? untracked(() => coming(props.one.turned)) : undefined));
  const ground = () => (open().main.outgoing ? paper.blue : laidOut(open().main) ? paper.plain : paper.white);
  const strip = () => props.one.sheet !== undefined;
  let scroll!: ScrollRef;
  let head!: ViewRef;
  effect(() => {
    scroll.zoomTo({ scale: 1, animated: false });
    scroll.scrollTo({ y: 0, animated: false });
    if (!seen()) return;
    // Whoever has the screen read to them starts at what the letter is about.
    const timer = setTimeout(() => setAccessibilityFocus(head), 60);
    cleanup(() => clearTimeout(timer));
  });
  let words!: ViewRef;
  effect(() => {
    const one = id();
    void words.measure().then((at) => at && one === id() && want(MAIN, one, at.bounds.size.height));
  });
  return (
    <>
      <Scroll
        ref={scroll}
        class="absolute inset-0"
        contentStyle={{ paddingTop: desk().top, paddingBottom: desk().foot, ...sides() }}
        fadingEdgeLength={{ start: desk().top, end: 0 }}
        scrollbarInset={{ top: desk().top, bottom: desk().foot }}
        keyboardDismissMode="on-drag"
        keyboardShouldPersistTaps="handled"
        maximumZoomScale={4}
      >
        <View class={`rounded-[10px] ${ground()}`} style={{ marginHorizontal: EDGE, boxShadow: shadow() }}>
          <View
            ref={words}
            class="pt-6 pb-8 text-pretty"
            style={{ ...arrival(), paddingHorizontal: desk().letter.margin }}
            onLayout={(e) => want(MAIN, id(), e.bounds.size.height)}
            accessibilityLabel={open().thread.subject}
          >
            <Contents open={open()} head={(view) => (head = view)} />
          </View>
          <If when={strip()}>
            <View>
              <View
                class={`overflow-hidden rounded-b-[10px] ${paper.blue}`}
                style={{ minHeight: 54 * Math.max(1, fontScale()) }}
              >
                <Folded open={open()} />
              </View>
              <Holes seen />
            </View>
          </If>
        </View>
      </Scroll>
      <If when={props.one.ahead ? undefined : open().news}>
        {(news) => (
          <View
            class="pointer-events-box-none absolute"
            style={{ left: desk().room.left, width: desk().room.width, bottom: desk().foot }}
          >
            <News of={news()} />
          </View>
        )}
      </If>
    </>
  );
}
