import {
  cleanup,
  computed,
  effect,
  Image,
  linkedSignal,
  type PixelSize,
  signal,
  Text,
  untracked,
  View,
  type ViewRef,
} from "nsh";
import { Collapsible, TextView, type TextViewImage, type TextViewRef } from "nsh/base";
import { t } from "nsh/i18n";
import { OWN } from "../src/faces";
import { missingPictures } from "../src/files";
import { asides, type Match } from "../src/find";
import { answer, forward } from "../src/letters";
import { came, caught, cutOff, Here, inside, isAt, MAIN, matches, strange } from "../src/mail";
import { inShort } from "../src/meetings";
import { itemsAt, messageItems } from "../src/menus";
import { engine, type Message, type Thread } from "../src/native";
import { fileAt, look, type Picture, placeOf } from "../src/pictures";
import { copyLink, fetchRest, laidOut, openLink, passBy, showPictures, turn, unfolded } from "../src/reader";
import { aloud, coming, fullDate, human, moment, senderOf } from "../src/text";
import { Button, IconButton } from "../ui/Button";
import { focus } from "../ui/focus";
import { asking, menuAt, MenuButton } from "../ui/Menu";
import { Tip } from "../ui/Tip";
import { Attachments } from "./Attachments";
import { unfold } from "./motion";
import { Original, Ways } from "./Original";
import { typeset } from "./Paper";
import { Face } from "./Stamp";
import { People, Toward } from "./Who";

const onWhite = { quiet: "text-muted-foreground", line: "border-input", rule: "bg-input", well: "bg-well" };
const onBlue = { quiet: "text-blue-ink/85", line: "border-blue-ink/30", rule: "bg-blue-ink/30", well: "bg-blue-line" };
/** How letters are set: one column, quiet quotes, nothing the sender chose. People's are set like print. */
const setting = (root: string, code: string, { quiet, line, rule, well } = onWhite) => ({
  root,
  heading1: "text-2xl font-semibold",
  heading2: "text-xl font-semibold",
  heading3: "font-semibold",
  heading4: "font-semibold",
  heading5: "font-semibold",
  heading6: "font-semibold",
  strong: "font-semibold",
  link: "text-primary underline",
  blockquote: `border-l-2 pl-3.5 ${line} ${quiet}`,
  listMarker: quiet,
  rule: `my-1 h-px ${rule}`,
  code: `rounded-[4px] ${code} ${well}`,
  codeBlock: `rounded-[10px] ${well}`,
  codeBlockCode: "p-3 text-sm",
  tableGrid: `overflow-hidden rounded-[8px] ${line}`,
  tableCell: `px-3 py-2 text-sm ${line}`,
  // The engine keeps no colors: this is small print, and the next is a block of it.
  textStyle: `text-sm ${quiet}`,
  custom: `text-sm ${quiet}`,
});
export const lettering = {
  person: setting(`gap-[14px] ${typeset.letter} text-foreground`, "text-base"),
  machine: setting("gap-[13px] text-base/[25px] text-foreground", "text-sm"),
  mine: setting(`gap-[14px] ${typeset.letter} text-blue-ink`, "text-base", onBlue),
  /** Small print: a signature, whose lines stand close together. */
  signature: setting(`gap-0 ${typeset.small} text-blue-ink/80`, "text-sm", onBlue),
};

/** The words themselves, or those of the letters before it that it has `quoted`. */
export function Words(props: { of: Message; html: string; quoted?: boolean; as?: keyof typeof lettering }) {
  const typed = () => human(props.of.kind) && !props.of.meeting?.form;
  const classes = () => lettering[props.as ?? (props.of.outgoing ? "mine" : typed() ? "person" : "machine")];
  const pictures: Among[] = [];
  const at = Here();
  let view!: TextViewRef;
  const own = ({ message, quoted }: Match) => message === props.of.id && quoted === (props.quoted ?? false);
  const found = computed(() => (at === MAIN ? matches().filter(own) : []));
  const now = () => found().findIndex(isAt);
  // The place that one goes to comes into view, and then the letter is left where it is.
  const asked = came(at, own);
  effect(() => {
    if (asked()) view.revealRange(untracked(() => found()[now()]));
  });
  return (
    <TextView
      ref={view}
      html={props.html}
      extensions={asides}
      classes={props.quoted ? { ...classes(), root: `${classes().root} opacity-75` } : classes()}
      searchMatches={found()}
      currentSearchMatch={now() < 0 ? null : now()}
      selectable
      onLinkPress={(e) => openLink(e.url, props.of)}
      linkMenus={[
        { id: "openLink", label: t("link.open") },
        // Not "copyLink", by which NSH would copy the "mailto:" before an address too.
        { id: "copy", label: t("link.copy") },
      ]}
      onContextMenuSelect={({ id, url }) => void (id === "copy" && copyLink(url!))}
      renderImage={(it, { link }) => <Drawn it={it} link={link?.url} of={props.of} among={pictures} />}
    />
  );
}

/** A picture of a letter, and whether it is no more than a sign among its words. */
type Among = { picture: Picture; sign: () => boolean };

/** A picture among the words: as large as its letter says or as it is, and no wider than the lines are. */
function Drawn(props: { it: TextViewImage; link?: string; of: Message; among: Among[] }) {
  const { it, link, among } = props;
  const at = Here();
  let view!: ViewRef;
  const own = signal<PixelSize | null>(null);
  const size = computed(() => {
    const [width, height] = [Number(it.width), Number(it.height)];
    const ratio = width / height || (own() ? own()!.width / own()!.height : 1);
    const across = width || height * ratio || own()?.width || 0;
    return { width: across, height: across / ratio };
  });
  const sign = () => Math.min(size().width, size().height) < 48;
  const file = fileAt(props.of, it.src);
  const picture: Picture = { from: file ?? it.src, about: it.alt, place: () => placeOf(view) };
  if (file) {
    const one = { picture, sign };
    among.push(one);
    cleanup(() => among.splice(among.indexOf(one), 1));
    Image.getSize(it.src).then(own.set, () => {});
  }
  const closer = () => {
    const all = among.filter((one) => !one.sign()).map((one) => one.picture);
    look({ all, at: all.indexOf(picture), window: at.window });
  };
  return (
    <If when={file} else={<Text class="text-muted-foreground">{it.alt}</Text>}>
      <View
        ref={(it) => (view = it)}
        // A press on one in a link is one on the link.
        onPress={link || sign() ? undefined : closer}
        {...asking(() => itemsAt(at, props.of, link, sign() ? undefined : picture, closer), at.window)}
        class={`max-w-full overflow-hidden ${sign() ? "" : "rounded-[8px]"}`}
        style={{
          width: size().width,
          aspectRatio: size().width / size().height || 1,
          cursor: link ? "pointer" : sign() ? "auto" : "zoom-in",
          // One no higher than the lines has its middle where the capital letters have theirs.
          verticalAlign: size().height > 28 ? "baseline" : 6 - size().height / 2,
        }}
      >
        <Image src={it.src} accessibilityLabel={it.alt} class="flex-1" />
      </View>
    </If>
  );
}

/** What a letter says, with what came along. In a row of its conversation it is `inset`. */
export function MessageBody(props: { message: Message; inset?: boolean }) {
  const at = Here();
  const message = () => props.message;
  // It unfolds for whoever goes to what was found there.
  const asked = came(at, ({ message, quoted }) => quoted && message === props.message.id);
  const history = linkedSignal(() => asked() > 0);
  effect(() => {
    const one = at.window + message().id;
    if (!history()) return;
    unfolded.add(one);
    return () => unfolded.delete(one);
  });
  // A server sends pictures when somebody looks at the letter, and each shows once it is here.
  const bare = computed(() => (!cutOff() && missingPictures(message()).length ? message().id : null));
  effect(() => {
    if (bare()) void engine.fetchFiles(untracked(() => missingPictures(message())).map(({ id }) => id)).catch(() => {});
  });
  return (
    <View>
      <If when={!laidOut(message())} else={<Original message={message()} inset={props.inset} />}>
        {/* A page has menus of its own, and on Linux it would not hear that somebody wants one if this was around it. */}
        <View onContextMenu={(e) => menuAt(e.pagePosition, messageItems(at, message()), at.window)}>
          <If when={message().html} else={<Blank message={message()} />}>
            <Words of={message()} html={message().html} />
          </If>
          <If when={message().history}>
            <View class="mt-5 self-start">
              <Button
                small
                kind="quiet"
                icon={history() ? "chevron-down" : "chevron-right"}
                label={t("history")}
                onPress={() => history.update((on) => !on)}
                class="-ml-3"
              />
            </View>
            <If when={history()}>
              <View class="mt-3">
                <Words of={message()} html={message().history} quoted />
              </View>
            </If>
          </If>
        </View>
      </If>
      <If when={message().held !== "whole"}>
        <Rest of={message()} />
      </If>
      <Attachments files={message().attachments} />
    </View>
  );
}

/**
 * Another letter of the conversation: one line, until somebody wants to read it. Unread ones are open, except for those
 * about a meeting, of which the line says enough, and among what the user sent. Whatever is not of the colour of the
 * sheet lies there on a piece of its own, which needs no line to part it from the next.
 */
export function MessageRow(props: { message: Message; among: Message[]; thread: Thread; on: "white" | "blue" }) {
  const at = Here();
  const message = () => props.message;
  const doubtful = () => caught(props.thread);
  const about = () => message().ownSubject && message().subject;
  const says = () => (message().meeting && !message().outgoing ? inShort(message(), props.among) : message().snippet);
  const news = untracked(() => !at.sent() && props.message.unread && !props.message.meeting);
  // It unfolds too for whoever goes to what was found in it.
  const asked = came(at, ({ message }) => message === props.message.id);
  const open = linkedSignal(() => asked() > 0 || news);
  /** Whether it was open before. What nobody asks for need not be laid out. */
  const known = computed((was: boolean | undefined) => was || open());
  const all = signal(false);
  let row!: ViewRef;
  // Nothing is found in what is not here.
  effect(() => {
    if (inside() && message().held !== "whole") void fetchRest(message().id).catch(() => {});
  });
  const toggle = () => {
    open.update((on) => !on);
    if (open()) row.reveal({ vertical: "nearest" });
  };
  const who = () => (message().outgoing ? t("me") : senderOf(message()));
  const other = () => message().outgoing === (props.on === "white");
  const piece = () => (other() ? (message().outgoing ? "bg-blue" : "bg-paper") : "");
  const ink = () => (message().outgoing ? "text-blue-ink" : "text-foreground");
  const quiet = () => (message().outgoing ? "text-blue-ink/85" : "text-muted-foreground");
  const line = () => (props.on === "blue" ? "border-blue-line" : "border-border");
  return (
    <Collapsible
      ref={row}
      open={open()}
      reveal
      revealSpring={unfold}
      class={other() ? "" : `border-b last:border-b-0 ${line()}`}
      content={
        <If when={known()}>
          <View class={other() ? `mb-3 rounded-[10px] px-6 py-5 ${piece()}` : "pt-2 pb-7"}>
            <If when={all()}>
              <People of={message()} class="mb-4" />
            </If>
            <Ways of={message()} class="mb-4" />
            <If when={about()}>
              {(about) => (
                <Text
                  role="header"
                  class={`mb-2 text-lg font-semibold select-text ${ink()} ${human(message().kind) ? "font-letter" : ""}`}
                >
                  {about()}
                </Text>
              )}
            </If>
            <MessageBody inset message={message()} />
            <View class="mt-3 -mb-2 -ml-2.5 flex-row self-start">
              <Acts of={message()} name={who()} thread={props.thread} blue={message().outgoing} />
            </View>
          </View>
        </If>
      }
    >
      <View
        role="button"
        accessibilityLabel={aloud(who(), moment(message().date), about(), says())}
        accessibilityState={{ expanded: open() }}
        onPress={toggle}
        {...asking(() => messageItems(at, message()), at.window)}
        class={`group -mx-3 my-1.5 min-h-12 flex-row items-center gap-3 rounded-[10px] px-3 transition-colors duration-120 ${piece()} ${message().outgoing ? "hover:bg-blue-low" : "hover:bg-hover"} ${focus}`}
      >
        <Face
          of={message().outgoing ? OWN : message().from.address}
          name={senderOf(message())}
          machine={!message().outgoing && !human(message().kind)}
          doubtful={doubtful()}
          size={28}
        />
        <Text class={`shrink-0 text-sm font-medium ${ink()}`}>{who()}</Text>
        <View class="min-w-0 flex-1 flex-row items-center">
          <If
            when={open()}
            else={
              <Text class={`min-w-0 flex-1 truncate text-sm ${quiet()}`}>
                <If when={about()}>{(about) => <Text class={ink()}>{`${about()}\u2003`}</Text>}</If>
                {says()}
              </Text>
            }
          >
            <View class="-ml-2.5 min-w-0 shrink">
              <Toward of={message()} open={all()} onPress={() => all.update((on) => !on)} />
            </View>
          </If>
        </View>
        <Text
          class={`text-xs ${open() ? "" : "group-hover:hidden"} ${quiet()}`}
          tooltip={<Tip label={fullDate(message().date)} />}
        >
          {moment(message().date)}
        </Text>
        {/* Once it is open they stand under its words. */}
        <If when={!open()}>
          <View class="-mr-1.5 hidden flex-row group-hover:flex">
            <Acts small of={message()} name={who()} thread={props.thread} blue={message().outgoing} />
          </View>
        </If>
      </View>
    </Collapsible>
  );
}

/** What can be done with one letter of a conversation by itself. */
function Acts(props: { of: Message; name: string; thread: Thread; small?: boolean; blue?: boolean }) {
  const at = Here();
  return (
    <>
      {/* Whoever was not let in yet gets no answer. */}
      <If when={!strange(props.thread)}>
        <IconButton
          small={props.small}
          blue={props.blue}
          icon="reply"
          label={t("act.reply")}
          of={props.name}
          onPress={() => answer(at, false, props.of)}
        />
        <If when={props.of.to.length + props.of.cc.length > 1}>
          <IconButton
            small={props.small}
            blue={props.blue}
            icon="reply-all"
            label={t("act.replyAll")}
            of={props.name}
            onPress={() => answer(at, true, props.of)}
          />
        </If>
      </If>
      <IconButton
        small={props.small}
        blue={props.blue}
        icon="forward"
        label={t("act.forward.word")}
        of={props.name}
        onPress={() => void forward(at, props.of)}
      />
      <MenuButton items={() => messageItems(at, props.of, true)}>
        {(open) => (
          <IconButton
            small={props.small}
            blue={props.blue}
            icon="ellipsis"
            label={t("act.more")}
            of={props.name}
            on={open()}
          />
        )}
      </MenuButton>
    </>
  );
}

/** Stands in for a letter without words. */
function Blank(props: { message: Message }) {
  const show = () => {
    showPictures(props.message);
    turn(props.message);
  };
  return (
    <If
      when={props.message.remoteImages}
      else={
        <If when={!props.message.attachments.length && props.message.held === "whole"}>
          <Text class="text-base text-muted-foreground">{t("blank")}</Text>
        </If>
      }
    >
      <View class="flex-row items-center gap-3">
        <Text class="text-base text-muted-foreground">{t("blank.pictures")}</Text>
        <Button small icon="image" label={t("original.pictures")} onPress={show} />
      </View>
    </If>
  );
}

/** Stands at the end of a letter while the rest of it comes in, or in its place. */
function Rest(props: { of: Message }) {
  const failed = signal<string | null>(null);
  const id = computed(() => props.of.id);
  const fetch = () => fetchRest(id()).catch((error: Error) => failed.set(error.message));
  effect(() => {
    const one = id();
    void fetch();
    return () => passBy(one);
  });
  const again = () => {
    failed.set(null);
    void fetch();
  };
  return (
    <View class="mt-4 flex-row items-center gap-3">
      <Text class="shrink text-sm text-muted-foreground">{failed() ?? coming(props.of)}</Text>
      <If when={failed()}>
        <Button small label={t("rest.again")} onPress={again} />
      </If>
    </View>
  );
}
