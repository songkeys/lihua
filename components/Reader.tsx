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
import { desk, doorstep, TOP } from "../src/desk";
import { beside, onDesk, openDraft } from "../src/letters";
import {
  catchUp,
  caught,
  glide,
  leaving,
  mailbox,
  next,
  type Open,
  outgoing,
  page,
  query,
  type Row,
  select,
  strange,
} from "../src/mail";
import type { Message } from "../src/native";
import { laidOut } from "../src/reader";
import { sheet, signingIn } from "../src/signin";
import { face, listed, moment, nameOf, people, senderOf, spaced, to } from "../src/text";
import { Button } from "../ui/Button";
import { Tip } from "../ui/Tip";
import { Lone, Slip } from "./Answer";
import { Kind } from "./Composer";
import { flight } from "./flight";
import { Head, Note, ownSubject, STAMP } from "./Head";
import { MessageBody, MessageRow, named } from "./MessageView";
import { bring, coming, settle, slide } from "./motion";
import { Ways } from "./Original";
import { lying as shadow, paper } from "./Paper";
import { centre, foresee, lean, lies, type Lying, lying, share, sliding, tall, want } from "./pile";
import { Code } from "./rows";
import { OWN, Paid, Stamp } from "./Stamp";
import { Trace } from "./Trace";

/** Where the light falls: on what the user has before them. */
export function lit() {
  const { width, height, middle } = desk();
  const y = (TOP + height) / 2;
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
    return { x: centre().x, y: TOP + white + blue / 2 };
  };
  return (
    <>
      <Behind seen={!under()} />
      <Each of={lying()} key={(one) => one.key}>
        {(one) => (
          <Flying
            id={one().id}
            at={middle(one())}
            behind={untracked(one).behind}
            ahead={one().ahead}
            under={under()}
            over={leaving().some(({ sheet, letter, draft }) => sheet && (letter ?? draft)!.threadId === one().key)}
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
              top: TOP,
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
          when={thread().kind === "person"}
          else={
            <View class={`${STAMP} aspect-square`}>
              <Paid of={thread().address} name={face(thread())} doubtful={caught(thread())} class="inset-0" />
            </View>
          }
        >
          <Stamp
            of={thread().address}
            name={face(thread())}
            doubtful={caught(thread())}
            class={`${STAMP} rotate-3`}
          />
        </If>
      )}
    </If>
  );
}

/**
 * Around what lies on the desk, for it to leave with all that lies beside it once it is dealt with, and to come back so.
 * It is `at` a place in the window, and comes from as many places `behind` as it lay. It may lie `under` what is written
 * meanwhile, or `over` what leaves from under it. While it is only got ready `ahead`, nobody knows that it is there.
 */
export function Flying(props: {
  id: string;
  at: { x: number; y: number };
  behind?: number;
  ahead?: boolean;
  under?: boolean;
  over?: boolean;
  children?: JSX.Element;
}) {
  const ahead = computed(() => props.ahead ?? false);
  const { flying, from, style } = flight(
    () => (ahead() ? "" : props.id),
    () => props.at,
  );
  const place = createAnimatedValue(0);
  effect(() => {
    if (ahead()) return;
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
      style={{ zIndex: flying() || props.over ? 10 : 0 }}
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
  const hidden = () => props.one.ahead ?? false;
  const ground = () => (open().main.outgoing ? paper.blue : laidOut(open().main) ? paper.plain : paper.white);
  return (
    <View
      ref={sliding(all, hidden)}
      class="absolute"
      style={{ top: TOP, left: desk().letter.left, width: desk().letter.width, height: all() }}
    >
      <View class={`absolute inset-0 rounded-[8px] ${ground()}`} style={{ boxShadow: shadow() }} />
      <View
        ref={sliding(() => now().white, hidden)}
        class={`absolute inset-x-0 top-0 overflow-hidden ${now().blue ? "rounded-t-[8px]" : "rounded-[8px]"} ${ground()}`}
        style={{ height: now().white }}
        accessibilityLabel={open().thread.subject}
      >
        <Words open={open()} turned={props.one.turned} ahead={props.one.ahead} />
      </View>
    </View>
  );
}

/** Who, what about, and what it says, with what else belongs to the conversation under it. */
function Words(props: { open: Open; turned?: boolean; ahead?: boolean }) {
  const thread = () => props.open.thread;
  const main = () => props.open.main;
  // What is older, or written since, is under it.
  const others = () => props.open.messages.filter(({ id }) => id !== main().id).reverse();
  const ahead = computed(() => props.ahead ?? false);
  /** They come once as it is opened, whatever becomes of the letter afterwards. */
  const arrival = computed(() => (ahead() ? undefined : untracked(() => coming(props.turned))));
  /** Whoever has the screen read to them starts at what the letter is about. */
  let head!: ViewRef;
  effect(() => void (ahead() || setTimeout(() => setAccessibilityFocus(head), 60)));
  let scroll!: ScrollRef;
  let top = 0;
  let height = 0;
  const turn = (by: number) => () =>
    !beside(thread().id) && !onDesk() && scroll?.scrollTo({ y: top + by * height, animated: true });
  effect(() => (ahead() ? undefined : keymap.bind({ space: turn(0.85), "shift+space": turn(-0.85) }, { repeat: true })));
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
      >
        <View
          class="pt-7 pb-8 text-pretty"
          style={{ paddingHorizontal: desk().letter.margin }}
          onLayout={(e) => want(thread().id, e.bounds.size.height)}
        >
          <View ref={head}>
            <If when={!main().outgoing} else={<Own message={main()} />}>
              <Top open={props.open} />
            </If>
          </View>
          <View class="mt-4">
            <MessageBody message={main()} />
          </View>
          <If when={others().length}>
            <View class={`mt-8 border-t ${main().outgoing ? "border-blue-line" : "border-border"}`}>
              <Each of={others()} key={(message: Message) => message.id}>
                {(message) => (
                  <MessageRow
                    message={message()}
                    on={main().outgoing ? "blue" : "white"}
                    doubtful={caught(thread())}
                  />
                )}
              </Each>
            </View>
          </If>
          <Trace activity={props.open.activity} />
        </View>
      </Scroll>
      <If when={ahead() ? undefined : props.open.news}>{(news) => <News of={news()} />}</If>
    </>
  );
}

/** Over the end of a letter: that another one came to the conversation, for whoever wants to turn to it. */
function News(props: { of: Message }) {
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
  const details = signal(false);
  return (
    <>
      <Head
        thread={thread()}
        name={senderOf(message())}
        address={message().from.address}
        at={message().date}
        onPress={() => {
          glide();
          details.update((on) => !on);
        }}
        expanded={details()}
      >
        <If when={details()}>
          <View class="mt-1.5 gap-0.5">
            <If when={!strange(thread())}>
              <Text class="select-text text-sm text-muted-foreground">{message().from.address}</Text>
            </If>
            <Text class="select-text text-sm text-muted-foreground">
              {to(listed([...message().to, ...message().cc].map(named)))}
            </Text>
          </View>
        </If>
      </Head>
      <If when={thread().code}>
        <View class="mt-4">
          <Code main thread={thread()} />
        </View>
      </If>
      <Ways of={message()} />
      <If when={thread().note}>{(note) => <Note note={note()} class="select-text" />}</If>
    </>
  );
}

/** The top of a letter the user wrote: whom it went to, and what about, under their own stamp. */
function Own(props: { message: Message }) {
  const message = () => props.message;
  return (
    <View class="min-h-[76px]">
      <Kind icon="send">{`${to(people([...message().to, ...message().cc].map(nameOf)))}　${moment(message().date)}`}</Kind>
      <Text role="header" class={`select-text ${ownSubject}`}>
        {message().subject || t("draft.untitled")}
      </Text>
      <Stamp of={OWN} class={`absolute top-0 -right-2 rotate-3 ${STAMP}`} />
    </View>
  );
}
