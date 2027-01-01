// What assistants are about to send: a slip for each letter, for the user to read it and to stop it. On a computer they
// lie over all other apps, and elsewhere in Lihua itself.
import { createMotion, Overlay, safeArea, Scroll, signal, Text, untracked, View, type ViewStyle } from "nsh";
import { t } from "nsh/i18n";
import { away, type Card, cards, held, left, letGo, stop } from "../src/counting";
import { small } from "../src/desk";
import { edit, editApart, goesTo } from "../src/letters";
import { glide, go } from "../src/mail";
import { type Draft, engine } from "../src/native";
import { attached } from "../src/placed";
import { signatureOf, signs } from "../src/signatures";
import { aloud, assistant, spaced } from "../src/text";
import { floats, showMain } from "../src/windows";
import { Button } from "../ui/Button";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import { saying } from "../ui/Toast";
import { Everyone, Remark } from "./Answer";
import { LAIN, Sender } from "./Composer";
import { DraftFiles } from "./LetterFiles";
import { Outgoing, Signed } from "./Outgoing";
import { paper, serif } from "./Paper";
import { Face } from "./Stamp";

/** How wide one is with its words, but on a small screen, which has no more room. */
export const WIDE = 468;
/** How many there is room for. */
const MOST = 6;

/** The one whose words are out. */
const unfolded = signal<string | null>(null);

/** Of many those that leave first. The others lie in Drafts until it is their turn. */
export function Slips(props: { width: number }) {
  const more = () => Math.max(0, cards().length - MOST);
  const drafts = () => {
    showMain();
    go("drafts");
  };
  return (
    <>
      <If when={more()}>
        <Button small label={t("float.more", { count: more() })} onPress={drafts} class="bg-popover-solid shadow-lg" />
      </If>
      <Each of={cards().slice(more())} key={({ draft }) => draft.id}>
        {(card) => <Slip card={card()} width={props.width} />}
      </Each>
    </>
  );
}

/** Where they lie in Lihua's own window, which is over what is said there. */
export const SlipsHere = (props: { style: ViewStyle }) => (
  <If when={!floats && cards().length}>
    <Overlay
      class={`pointer-events-box-none items-start justify-end gap-2 transition-transform duration-240 ease-out motion-reduce:transition-none ${saying() ? "-translate-y-14" : ""}`}
      style={{ top: safeArea().top + 6, ...props.style }}
    >
      <Slips width={props.style.width as number} />
    </Overlay>
  </If>
);

/**
 * Whose letter goes to whom, what about, and how long it is still here. A press has its words come out over that, and
 * what stops it stays where it is.
 */
function Slip(props: { card: Card; width: number }) {
  const draft = () => props.card.draft;
  const open = () => unfolded() === draft().id;
  const turn = () => {
    glide();
    unfolded.set(open() ? null : draft().id);
  };
  // Once the user has it leave at once, it is theirs.
  const agent = untracked(() => assistant(draft().agent));
  const who = () => spaced(t("float.who", { agent, names: goesTo(draft()) }));
  const subject = () => draft().subject || t("draft.untitled");
  const end = () => props.card.end;
  const said = () => (end() === "stopped" || end() === "late" ? t(`float.${end() as "stopped" | "late"}`) : who());
  const comes = createMotion({ enter: "fadeInUp", duration: 240 });
  return (
    <View class="max-h-full max-w-full shrink" style={comes.style}>
      <View
        class={`max-h-full shrink rounded-[16px] bg-popover-solid shadow-2xl ring-1 ring-input transition-opacity duration-160 ${props.card.fades ? "pointer-events-none opacity-0" : ""}`}
        style={{ width: open() && !small() ? Math.max(WIDE, props.width) : props.width }}
        onMouseEnter={() => held.set(true)}
        onMouseLeave={() => held.set(false)}
      >
        <View class="shrink overflow-hidden rounded-[16px]">
          <If when={open()}>
            <Each of={[draft()]} key={(one) => one.version}>
              {(one) => <Words draft={one()} />}
            </Each>
          </If>
          <View class="min-h-[58px] shrink-0 flex-row items-center gap-3 py-2.5 pr-3 pl-3">
            <View
              role="button"
              accessibilityLabel={aloud(said(), subject())}
              accessibilityState={{ expanded: open() }}
              onPress={turn}
              class={`min-w-0 flex-1 flex-row items-center gap-3 rounded-[8px] ${focus}`}
            >
              <View>
                <Face of={draft().to[0]?.address} name={goesTo(draft())} size={36} />
                <View class="absolute -right-1.5 -bottom-1 size-5 items-center justify-center rounded-full bg-popover-solid">
                  <Icon name="bot" class="size-3.5 tint-primary" />
                </View>
              </View>
              <View class="min-w-0 flex-1">
                <Text class="truncate text-small text-muted-foreground">{said()}</Text>
                <Text class="truncate text-sm font-semibold text-foreground">{subject()}</Text>
              </View>
            </View>
            <If when={open() && left(draft())}>
              <Button small kind="quiet" label={t("draft.now")} of={subject()} onPress={() => letGo(draft())} />
            </If>
            <Now card={props.card} />
          </View>
        </View>
      </View>
    </View>
  );
}

/** How it stands, and what can be done about that. */
function Now(props: { card: Card }) {
  const draft = () => props.card.draft;
  return (
    <If when={props.card.end === "stopped"} else={<Going card={props.card} />}>
      <Mine draft={draft()} />
    </If>
  );
}

function Going(props: { card: Card }) {
  const draft = () => props.card.draft;
  return (
    <If
      when={!props.card.end && left(draft())}
      else={
        <If when={props.card.end} else={<Text class="text-small text-aside">{t("draft.sending")}</Text>}>
          <View class="flex-row items-center gap-1.5">
            <Icon name="check" class="size-3.5 tint-done" />
            <Text class="text-small text-aside">{t("float.sent")}</Text>
          </View>
        </If>
      }
    >
      {(time) => (
        <>
          <Text class="text-small text-aside" style={{ fontVariant: ["tabular-nums"] }}>
            {time()}
          </Text>
          <Button small label={t("draft.stop")} of={draft().subject} onPress={() => stop(draft())} />
        </>
      )}
    </If>
  );
}

/** The way to change one that was stopped. It comes where that was pressed, and a second press of two is not for it. */
function Mine(props: { draft: Draft }) {
  const since = Date.now();
  const press = () => {
    if (Date.now() - since < LAIN) return;
    const { draft } = props;
    away(draft);
    floats ? editApart(draft) : edit(draft);
  };
  return <Button small label={t("draft.edit")} of={props.draft.subject} onPress={press} />;
}

/** The letter as it will arrive, and why the assistant wrote it. */
function Words(props: { draft: Draft }) {
  const { draft } = props;
  return (
    <View class={`min-h-0 shrink ${paper.blue}`}>
      <Scroll class="min-h-0 shrink" contentClass="px-5 pt-4 pb-5" fadingEdgeLength={{ start: 12, end: 32 }}>
        <Text role="header" class={`${serif} text-xl font-semibold text-pretty text-blue-ink`}>
          {draft.subject || t("draft.untitled")}
        </Text>
        <Everyone draft={draft} />
        <Sender accountId={draft.accountId} from={draft.from} />
        <If when={draft.reason}>{(reason) => <Remark>{reason()}</Remark>}</If>
        <View class="pt-3.5">
          <Outgoing html={engine.written(draft.body)} files={draft.files} />
          <If when={signs(draft) ? signatureOf(draft) : undefined}>
            {(one) => (
              <View class="pt-3.5">
                <Signed by={one()} />
              </View>
            )}
          </If>
        </View>
        <If when={attached(draft).length}>
          <View class="pt-3.5 -mb-3">
            <DraftFiles files={attached(draft)} />
          </View>
        </If>
      </Scroll>
    </View>
  );
}
