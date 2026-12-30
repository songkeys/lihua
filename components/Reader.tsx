import {
  announce,
  computed,
  createAnimatedValue,
  effect,
  type JSX,
  keymap,
  reduceMotion,
  Scroll,
  type ScrollRef,
  setAccessibilityFocus,
  signal,
  Text,
  untracked,
  View,
  type ViewRef,
} from "nsh";
import { t } from "nsh/i18n";
import { desk, doorstep } from "../src/desk";
import { OWN } from "../src/faces";
import { beside, onDesk, openDraft } from "../src/letters";
import {
  catchUp,
  caught,
  mailbox,
  next,
  type Open,
  others,
  outgoing,
  page,
  query,
  type Row,
  select,
} from "../src/mail";
import { deed } from "../src/meetings";
import type { Message, Thread } from "../src/native";
import { laidOut } from "../src/reader";
import { sheet, signingIn } from "../src/signin";
import { face, human, nameOf, people, senderOf, spaced, to } from "../src/text";
import { Button } from "../ui/Button";
import { Tip } from "../ui/Tip";
import { touch } from "../ui/touch";
import { Lone, Slip } from "./Answer";
import { Kind } from "./Composer";
import { flight } from "./flight";
import { Head, Note, ownSubject, Place, STAMP } from "./Head";
import { Invitation } from "./Invitation";
import { MessageBody, MessageRow } from "./MessageView";
import { bring, coming, settle, slide } from "./motion";
import { Ways } from "./Original";
import { lying as shadow, paper } from "./Paper";
import { centre, foresee, lean, lies, type Lying, lying, share, sliding, tall, want } from "./pile";
import { Code } from "./rows";
import { Paid, Stamp } from "./Stamp";
import { Trace } from "./Trace";
import { People, Toward } from "./Who";

/** Where the light falls: on what the user has before them. */
export function lit() {
  const { width, height, middle, top } = desk();
  const y = (top + height) / 2;
  if (!mailbox()) return { x: sheet() ? doorstep().pair + doorstep().letter + doorstep().blue / 2 : width / 2, y };
  return tall() && (page() !== "activity" || query() !== null) ? centre() : { x: middle, y };
}

/** What is open, on those that come after it, with what leaves over it, and what gives way to a letter that comes back under it. */
export function Reader() {
  foresee();
  /** It gives way to what is written meanwhile, and is there again after it. */
  const under = () => onDesk() !== null || signingIn() !== null;
  const middle = (one: Lying) => {
    if (!one.leaves?.sheet) return centre();
    const { white, blue } = share(one);
    return { x: centre().x, y: desk().top + white + blue / 2 };
  };
  return (
    <>
      <Behind seen={!under()} />
      <Each of={lying()} key={(one) => one.paper ?? one.key}>
        {(one) => (
          <Flying
            id={one().id}
            of={one().key}
            at={middle(one())}
            behind={untracked(one).behind}
            ahead={one().ahead}
            under={under()}
          >
            <If when={one().open} else={<Lone draft={one().draft!} leaves={one().leaves} />}>
              <If when={one().blue} else={<Letter one={one()} />}>
                <Slip one={one()} />
              </If>
            </If>
          </Flying>
        )}
      </Each>
    </>
  );
}

/** How many of the letters that come next look out from under the open one. */
const PLACES = [2, 1];

/**
 * The letters that come after the open one lie under it, each a little further out. One sees whose they are, and takes
 * one out by pressing it. The sheets stay where they are as one goes on: it is the letter on top that is another one.
 */
function Behind(props: { seen: boolean }) {
  effect(() => {
    const ids = next().map(({ id }) => id);
    // The one that is taken up lay there until now.
    queueMicrotask(() => lies(ids));
  });
  return (
    <Each of={PLACES}>
      {(at) => {
        const row = () => next()[at() - 1];
        /** It keeps its stamp until it has gone in under the others. */
        const shown = computed<Row | undefined>((last) => row() ?? last);
        const there = () => row() !== undefined && tall() > 0 && props.seen;
        const over = signal(false);
        const place = createAnimatedValue(untracked(there) ? at() : 0);
        effect(() => bring(place, there() ? at() + (over() ? 9 / desk().step : 0) : 0, settle));
        const open = () => {
          const one = row();
          if (one?.type === "draft") openDraft(one.draft);
          else if (one) select(one.id);
        };
        return (
          <View
            ref={sliding(tall)}
            class={`absolute rounded-[8px] ${there() ? "" : "pointer-events-none"} ${mine(shown()) ? paper.blue : paper.white}`}
            style={{
              top: desk().top,
              left: desk().letter.left,
              width: desk().letter.width,
              height: tall(),
              boxShadow: shadow(),
              opacity: tall() && props.seen ? 1 : 0,
              transform: lean(place),
            }}
            role="button"
            focusable={false}
            disabled={!there()}
            accessibilityElementsHidden={!there()}
            accessibilityLabel={t("next", { name: nameIn(row()) })}
            tooltip={<Tip label={nameIn(row())} />}
            onMouseEnter={() => over.set(true)}
            onMouseLeave={() => over.set(false)}
            onPress={open}
          >
            <If when={shown()}>
              {(row) => (
                <View class="absolute top-6" style={{ right: desk().letter.margin / 2 }}>
                  <Seal of={row()} />
                </View>
              )}
            </If>
          </View>
        );
      }}
    </Each>
  );
}

/** Whether the user wrote what a row stands for. */
const mine = (row?: Row) => row?.type === "draft" || outgoing();
const nameIn = (row?: Row) => {
  if (row?.type === "thread") return face(row.thread);
  return row?.type === "draft" ? people(row.draft.to.map(nameOf)) || t("draft.nobody") : "";
};

/** What a letter is stamped with. */
function Seal(props: { of: Row }) {
  const thread = () => (props.of.type === "thread" && !outgoing() ? props.of.thread : undefined);
  return (
    <If when={thread()} else={<Stamp of={OWN} class={`${STAMP} rotate-3`} />}>
      {(thread) => (
        <If
          when={human(thread().kind)}
          else={
            <View class={`${STAMP} aspect-square`}>
              <Paid of={thread().address} name={face(thread())} doubtful={caught(thread())} class="inset-0" />
            </View>
          }
        >
          <Stamp of={thread().address} name={face(thread())} doubtful={caught(thread())} class={`${STAMP} rotate-3`} />
        </If>
      )}
    </If>
  );
}

/**
 * Around what lies on the desk, for it to leave with all that lies beside it once it is dealt with, and to come back so.
 * It is `at` a place in the window, and comes from as many places `behind` as it lay, each time that it is around another
 * one. It may lie `under` what is written meanwhile. While it is only got ready `ahead`, nobody knows that it is there.
 */
export function Flying(props: {
  id: string;
  of?: string;
  at: { x: number; y: number };
  behind?: number;
  ahead?: boolean;
  under?: boolean;
  children?: JSX.Element;
}) {
  const ahead = () => props.ahead ?? false;
  const { flying, from, style } = flight(
    () => (ahead() ? "" : props.id),
    () => props.at,
  );
  const seen = computed(() => (ahead() ? undefined : (props.of ?? "")));
  const place = createAnimatedValue(0);
  effect(() => {
    if (seen() === undefined) return;
    place.set(reduceMotion() ? 0 : untracked(() => props.behind ?? 0));
    void place.spring(0, slide);
  });
  const under = () => props.under && !flying();
  const still = () => flying() || under() || ahead();
  return (
    <View
      disabled={still()}
      accessibilityElementsHidden={still()}
      class={`absolute inset-0 transition-opacity duration-180 ${still() ? "pointer-events-none" : "pointer-events-box-none"} ${under() ? "opacity-0" : ""}`}
      style={{ zIndex: flying() ? 10 : 0 }}
    >
      <View
        class={`absolute inset-0 ${still() ? "pointer-events-none" : "pointer-events-box-none"}`}
        style={
          flying()
            ? { ...style(), transformOrigin: [from().x, from().y] }
            : { transform: lean(place), transformOrigin: [props.at.x, props.at.y], opacity: ahead() ? 0 : 1 }
        }
      >
        {props.children}
      </View>
    </View>
  );
}

/** The letter itself, on the ground it shares with the blue sheet, so that the two throw one shadow. */
function Letter(props: { one: Lying }) {
  const open = () => props.one.open!;
  const now = () => share(props.one);
  const all = () => now().white + now().blue;
  const seen = () => (props.one.ahead ? undefined : props.one.key);
  const ground = () => (open().main.outgoing ? paper.blue : laidOut(open().main) ? paper.plain : paper.white);
  return (
    <View
      ref={sliding(all, seen)}
      class="absolute"
      style={{ top: desk().top, left: desk().letter.left, width: desk().letter.width, height: all() }}
    >
      <View class={`absolute inset-0 rounded-[8px] ${ground()}`} style={{ boxShadow: shadow() }} />
      <View
        ref={sliding(() => now().white, seen)}
        class={`absolute inset-x-0 top-0 overflow-hidden ${now().blue ? "rounded-t-[8px]" : "rounded-[8px]"} ${ground()}`}
        style={{ height: now().white }}
        accessibilityLabel={open().thread.subject}
      >
        <Words open={open()} turned={props.one.turned} ahead={props.one.ahead} />
      </View>
    </View>
  );
}

/**
 * Who, what about, and what it says, with what else belongs to the conversation under it. Another letter may take its
 * place on the same paper.
 */
function Words(props: { open: Open; turned?: boolean; ahead?: boolean }) {
  const thread = () => props.open.thread;
  const main = () => props.open.main;
  const id = computed(() => thread().id);
  /** The letter as long as it is seen. */
  const seen = computed(() => (props.ahead ? undefined : id()));
  /** They come once as it is opened, whatever becomes of the letter afterwards. */
  const arrival = computed(() => (seen() ? untracked(() => coming(props.turned)) : undefined));
  let scroll!: ScrollRef;
  let top = 0;
  let height = 0;
  const turn = (by: number) => () =>
    !beside(id()) && !onDesk() && scroll?.scrollTo({ y: top + by * height, animated: true });
  /** Whoever has the screen read to them starts at what the letter is about. */
  let head!: ViewRef;
  effect(() => {
    if (touch) scroll.zoomTo({ scale: 1, animated: false });
    scroll.scrollTo({ y: 0, animated: false });
    if (!seen()) return;
    setTimeout(() => setAccessibilityFocus(head), 60);
    return keymap.bind({ space: turn(0.85), "shift+space": turn(-0.85) }, { repeat: true });
  });
  /** One that is as high as the letter before is not laid out anew, so it is asked how high it is. */
  let words!: ViewRef;
  effect(() => {
    const one = id();
    void words.measure().then((at) => at && one === id() && want(one, at.bounds.size.height));
  });
  return (
    <>
      <Scroll
        ref={scroll}
        class="flex-1"
        style={arrival()}
        scrollbarInset={{ top: 8 }}
        // Paper fades into paper. A page has colors of its own, and ends where the paper is cut.
        fadingEdgeLength={laidOut(main()) ? 0 : { start: 14, end: 20 }}
        onScroll={(e) => (top = e.offset.y)}
        onLayout={(e) => (height = e.bounds.size.height)}
        maximumZoomScale={touch ? 4 : 1}
        keyboardShouldPersistTaps="handled"
      >
        <View
          ref={words}
          class="pt-7 pb-8 text-pretty"
          style={{ paddingHorizontal: desk().letter.margin }}
          onLayout={(e) => want(id(), e.bounds.size.height)}
        >
          <Contents open={props.open} head={(view) => (head = view)} />
        </View>
      </Scroll>
      <If when={props.ahead ? undefined : props.open.news}>{(news) => <News of={news()} />}</If>
    </>
  );
}

/** Its head first, which is there anew for another letter. */
export function Contents(props: { open: Open; head?: (view: ViewRef) => void }) {
  const main = () => props.open.main;
  return (
    <>
      <Each of={[props.open]} key={({ thread }) => thread.id}>
        {(open) => (
          <View ref={props.head}>
            <If when={!open().main.outgoing} else={<Own thread={open().thread} message={open().main} />}>
              <Top open={open()} />
            </If>
          </View>
        )}
      </Each>
      <View class="mt-4">
        <If when={main().meeting && !main().outgoing} else={<MessageBody message={main()} />}>
          <Invitation message={main()} among={props.open.messages} />
        </If>
      </View>
      <If when={others(props.open).length}>
        <View class={`mt-8 border-t ${main().outgoing ? "border-blue-line" : "border-border"}`}>
          <Each of={others(props.open)} key={(message: Message) => message.id}>
            {(message) => (
              <MessageRow
                message={message()}
                among={props.open.messages}
                thread={props.open.thread}
                on={main().outgoing ? "blue" : "white"}
              />
            )}
          </Each>
        </View>
      </If>
      <Trace activity={props.open.activity} />
    </>
  );
}

/** Over the end of a letter: that another one came to the conversation, for whoever wants to turn to it. */
export function News(props: { of: Message }) {
  const said = () => spaced(t("news", { name: senderOf(props.of) }));
  effect(() => announce(said()));
  return (
    <View class="pointer-events-box-none absolute inset-x-0 bottom-4 items-center">
      <Button kind="primary" icon="mail" label={said()} onPress={() => void catchUp()} class="shadow-lg" />
    </View>
  );
}

/** The top of an open letter. */
function Top(props: { open: Open }) {
  const thread = () => props.open.thread;
  const message = () => props.open.main;
  return (
    <>
      <Head
        thread={thread()}
        message={message()}
        name={senderOf(message())}
        at={message().date}
        does={message().meeting ? deed(message(), props.open.messages) : undefined}
      />
      <If when={thread().code}>
        <View class="mt-4">
          <Code main thread={thread()} />
        </View>
      </If>
      {/* The email of an invitation is further down, and says so there. */}
      <If when={!message().meeting?.form}>
        <Ways of={message()} />
      </If>
      <If when={thread().note}>{(note) => <Note note={note()} class="select-text" />}</If>
    </>
  );
}

/** The top of a letter the user wrote: whom it went to, what about, and when, under their own stamp. */
function Own(props: { thread: Thread; message: Message }) {
  const message = () => props.message;
  const all = signal(false);
  return (
    <View class="min-h-[76px]">
      <View class="flex-row flex-wrap items-center gap-x-1 pr-20">
        <Kind icon="send">{to(people([...message().to, ...message().cc].map(nameOf)))}</Kind>
        <Toward bare of={message()} open={all()} onPress={() => all.update((on) => !on)} />
      </View>
      <If when={all()}>
        <People of={message()} class="mt-1.5 mb-2 pr-20" />
      </If>
      <Text role="header" class={`select-text ${ownSubject}`}>
        {message().subject || t("draft.untitled")}
      </Text>
      <Place blue of={props.thread} at={message().date} />
      <Stamp of={OWN} class={`absolute top-0 -right-2 rotate-3 ${STAMP}`} />
    </View>
  );
}
