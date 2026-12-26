import { computed, createAnimatedValue, effect, Image, Text, untracked, View } from "nsh";
import { onStamp, pictureOf, spoiled } from "../src/faces";
import { chinese, initial } from "../src/text";
import { strike } from "./motion";
import { stamp } from "./stamps";

const drawing = (svg: string) => `data:image/svg+xml,${encodeURIComponent(svg)}`;

/** The user's own stamp. */
export const OWN = "";

/**
 * A company's logo in the place of the picture, printed on the paper of the stamp. One with a ground of its own fills
 * that place: its corner lies under it, so large that nothing else of it is seen.
 */
function Emblem(props: { of: string; logo: string; fade: number }) {
  return (
    <View class="absolute top-[8.3%] left-[11.7%] h-[53.2%] w-[76.6%] items-center justify-center overflow-hidden rounded-[1px] mix-blend-multiply">
      <Image
        src={props.logo}
        fadeDuration={props.fade}
        class="absolute top-0 left-0 aspect-square w-full origin-top-left scale-[60]"
      />
      <Image
        src={props.logo}
        fadeDuration={props.fade}
        onError={() => spoiled(props.of)}
        class="aspect-square w-[72%] object-contain"
      />
    </View>
  );
}

/**
 * A person's stamp: people write letters, so letters carry one, always the same. It has a picture on it and their
 * initial, or a photo of them. Whoever writes for a company has its logo in the place of the picture, printed on the
 * paper of the stamp. Spam is `doubtful` and gets neither: it may come in the name of somebody the user knows. As wide
 * as the class says.
 */
export function Stamp(
  props: { doubtful?: boolean; class?: string } & (
    | { of: string; name: string }
    | { of: typeof OWN; name?: undefined }
  ),
) {
  const found = computed(() => (props.of && !props.doubtful ? onStamp(props.of) : null));
  const print = computed(() => drawing(stamp(props.of, initial(props.name ?? ""), found())));
  /** As it was shown first. What is found later takes the place of that, and not of nothing. */
  const first = computed(() => (props.of, untracked(print)));
  const late = () => print() !== first();
  const fade = () => (late() ? 200 : 0);
  return (
    <View class={`aspect-[128/156] shrink-0 ${props.class ?? ""}`} accessibilityElementsHidden>
      <Image src={print()} placeholder={late() ? first() : undefined} fadeDuration={fade()} class="absolute inset-0" />
      <If when={found()?.logo}>
        {(logo) => <Emblem of={props.of} logo={logo()} fade={fade()} />}
      </If>
    </View>
  );
}

/**
 * Where the stamp goes on a letter that goes out. The user's own shows there already, pale, and comes down on it as it
 * is sent; it may `wait` for that.
 */
export function Postage(props: { paid: boolean; waits?: boolean; class?: string }) {
  let paid = untracked(() => props.paid);
  const down = createAnimatedValue(paid ? 1 : 0);
  effect(() => {
    if (!props.paid) down.set(0);
    else if (!paid) void strike(down);
    paid = props.paid;
  });
  const by = (from: number, to: number) => down.interpolate({ inputRange: [0, 1], outputRange: [from, to] });
  return (
    <View class={`aspect-[128/156] w-[68px] shrink-0 ${props.class ?? ""}`} accessibilityElementsHidden>
      <View class={`rotate-2 ${props.waits ? "animate-pulse motion-reduce:animate-none" : ""}`}>
        <Stamp of={OWN} class="w-full opacity-30" />
      </View>
      <If when={props.paid}>
        <View
          class="absolute inset-0"
          style={{ opacity: by(0.5, 1), transform: [{ scale: by(1.5, 1) }, { rotateZ: by(-7, 2) }] }}
        >
          <Stamp of={OWN} class="w-full" />
        </View>
      </If>
    </View>
  );
}

/** The logo of a company, over the letter that stands for it without one, as when its mail is `doubtful`. */
function Logo(props: { of?: string; doubtful?: boolean; class: string }) {
  const logo = () => (props.of && !props.doubtful ? pictureOf(props.of, true) : null);
  return (
    <View
      class={`absolute overflow-hidden rounded-full bg-white transition-opacity duration-200 ${logo() ? "" : "opacity-0"} ${props.class}`}
    >
      <Image src={logo() ?? undefined} onError={() => spoiled(props.of!)} class="size-full object-contain" />
      <View class="absolute inset-0 rounded-full border border-input" />
    </View>
  );
}

/** What is printed on a machine's mail in the place of a stamp, with the first letter of its name. */
function paid(letter: string) {
  const zh = chinese();
  const [above, below] = zh ? ["自动", "寄出"] : ["SENT BY", "MACHINE"];
  const [size, space] = zh ? [13, 6] : [12, 1.4];
  return `<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 100 100">
<defs><path id="above" d="M16.6 50a33.4 33.4 0 0 1 66.8 0"/><path id="below" d="M6.5 50a43.5 43.5 0 0 0 87 0"/></defs>
<g fill="none" stroke="#000"><circle cx="50" cy="50" r="48" stroke-width="2"/><circle cx="50" cy="50" r="29" stroke-width="1.3"/></g>
<g text-anchor="middle" font-family="PingFang SC, Helvetica Neue, sans-serif" font-weight="600">
<g font-size="${size}" letter-spacing="${space}">
<text><textPath href="#above" startOffset="50%">${above}</textPath></text>
<text><textPath href="#below" startOffset="50%">${below}</textPath></text></g>
<text x="50" y="61" font-size="31">${letter}</text></g></svg>`;
}

/** That mark, as large as the class says, with the logo of a company where there is one. */
export function Paid(props: { of: string; name: string; doubtful?: boolean; class?: string }) {
  return (
    <View class={`absolute ${props.class ?? ""}`} accessibilityElementsHidden>
      <Image src={drawing(paid(initial(props.name)))} class="size-full tint-muted-foreground" />
      <Logo of={props.of} doubtful={props.doubtful} class="inset-[21%]" />
    </View>
  );
}

/** The same where it is small. */
export function Mark(props: { of?: string; name: string; doubtful?: boolean; class?: string; textClass?: string }) {
  return (
    <View
      class={`shrink-0 items-center justify-center rounded-full border border-input bg-paper ${props.class ?? ""}`}
      accessibilityElementsHidden
    >
      <Text class={`font-semibold text-muted-foreground ${props.textClass ?? "text-sm"}`}>{initial(props.name)}</Text>
      <Logo of={props.of} doubtful={props.doubtful} class="-inset-px" />
    </View>
  );
}
