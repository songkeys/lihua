import { computed, effect, fontScale, signal, Text, untracked, View, type ViewRef, WebView } from "nsh";
import { Menu } from "nsh/desktop";
import { t } from "nsh/i18n";
import { desk } from "../src/desk";
import { messageItems } from "../src/menus";
import { engine, type Message } from "../src/native";
import { laidOut, openLink, pictured, showPictures, turn } from "../src/reader";
import { Button } from "../ui/Button";
import { unfold } from "./motion";
import { ahead } from "./pile";

/**
 * Tells how high the page is, which is when it can be seen: at once, or a moment later if its pictures are there by then.
 * Those that come after that open up where they belong, for nothing to jump. It says how high it is again with every
 * picture and when it gets another width. Not when it only gets higher, or one that is as high as its window would never
 * stop. It is as much larger as all text is, but one that is too wide is made to fit. Its words keep the `margin` of
 * those above them, unless it is painted from edge to edge. In the dark one without a ground gets the white that it was
 * written on. Every link says where it leads, and on what is no word, link or picture it has the menu of the letter.
 */
const measure = (size: number, margin: number) => `(() => {
  const { documentElement: page, body } = document;
  for (const { style } of [page, body]) style.cssText += ";height:auto!important;min-height:0!important";
  page.style.setProperty("box-sizing", "border-box", "important");
  body.style.transformOrigin = "0 0";
  if ([page, body].every((it) => getComputedStyle(it).backgroundColor === "rgba(0, 0, 0, 0)")) {
    const ground = document.createElement("style");
    ground.textContent = "@media (prefers-color-scheme: dark) { html { background-color: Canvas } }";
    document.head.append(ground);
  }
  const inset = (by) => page.style.setProperty("padding-inline", by + "px", "important");
  const enlarge = (by) => {
    body.style.zoom = by;
    body.style.setProperty("--zoom", by);
  };
  // A long address or key goes on below if it has to, or all the other words would get small for it.
  const words = document.createTreeWalker(body, NodeFilter.SHOW_TEXT);
  while (words.nextNode())
    if (/[!-~]{40}/.test(words.currentNode.data)) words.currentNode.parentElement.style.overflowWrap = "anywhere";
  const pictures = [...document.images];
  let width;
  let said = 0;
  const painted = (element) => {
    const { left, right, height } = element.getBoundingClientRect();
    if (left > 4 || right < width - 4 || !height) return false;
    const { backgroundColor, backgroundImage } = getComputedStyle(element);
    return backgroundImage !== "none" || !["rgba(0, 0, 0, 0)", "rgb(255, 255, 255)"].includes(backgroundColor);
  };
  const lacking = (margin) => {
    if ([...body.querySelectorAll("*")].some(painted)) return 0;
    const words = document.createTreeWalker(body, NodeFilter.SHOW_TEXT);
    const range = document.createRange();
    let least = margin;
    while (words.nextNode()) {
      const { data, parentElement } = words.currentNode;
      // Before macOS 14.4 a page cannot say whether something in it is seen.
      const seen = parentElement.checkVisibility?.({ checkOpacity: true, checkVisibilityCSS: true });
      if (!data.trim() || seen === false) continue;
      range.selectNode(words.currentNode);
      const box = range.getBoundingClientRect();
      if (box.width > 1 && box.left >= 0) least = Math.min(least, box.left);
    }
    return margin - least;
  };
  const fit = () => {
    width = innerWidth;
    enlarge(${size});
    // With this the body also holds what its sender put somewhere on the page, over nothing.
    body.style.transform = "scale(1)";
    inset(0);
    // Nor for a picture that is wider than the paper. It gets smaller by itself, unless a table keeps it that wide.
    for (const it of pictures) {
      const box = it.getBoundingClientRect();
      if (box.width <= width) continue;
      it.style.cssText += ";max-width:100%!important;height:auto!important;aspect-ratio:" + box.width + "/" + box.height;
    }
    // One that is too wide as it is has little room to give away.
    const lack = ${margin} && lacking(page.scrollWidth > width ? 16 : ${margin});
    inset(lack);
    const share = () => {
      const wide = page.scrollWidth;
      return wide > width + 1 ? (width - 2 * lack) / (wide - lack) : 1;
    };
    const zoom = ${size} * share();
    enlarge(zoom);
    // No word gets smaller than nine pixels that way, and what stands in the middle moves. What is still too wide then
    // is made smaller as a picture is.
    const rest = share();
    body.style.transform = "scale(" + rest + ")";
    const { top } = body.getBoundingClientRect();
    const height = Math.ceil(Math.max(rest * page.getBoundingClientRect().height, top + rest * zoom * body.scrollHeight));
    // While pictures open up, there is room for all that is on its way.
    said = document.getAnimations().length ? Math.max(said, height) : height;
    nsh.postMessage(String(said));
  };
  const high = (it) => (parseFloat(getComputedStyle(it).height) || 0) + "px";
  /** Pictures that are still to come: the room there is for each until then, and its own style. */
  const late = new Map();
  const wait = (it) => {
    late.set(it, [high(it), it.style.cssText]);
    it.style.setProperty("height", high(it), "important");
    it.style.setProperty("opacity", "0", "important");
  };
  const came = ({ target, type }) => {
    const [height, style] = late.get(target) ?? [];
    if (height) target.style.cssText = style;
    fit();
    if (!height || type === "error" || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const open = [{ height, opacity: 0 }, { height: high(target), opacity: 1 }];
    target.animate(open, { duration: 260, easing: "ease-out" }).finished.then(fit);
  };
  new Promise((ready) => {
    const look = () => pictures.every(({ complete }) => complete) && ready();
    for (const it of pictures) for (const on of ["load", "error"]) it.addEventListener(on, look);
    setTimeout(ready, 150);
    look();
  }).then(() => {
    fit();
    for (const it of pictures) if (!it.complete) wait(it);
    addEventListener("resize", () => width !== innerWidth && fit());
    for (const on of ["load", "error"]) document.addEventListener(on, came, true);
    document.addEventListener("toggle", fit, true);
    document.fonts.addEventListener("loadingdone", fit);
    // The words do not wait for fonts from elsewhere.
    for (const sheet of document.querySelectorAll("link")) sheet.media = "all";
  });
  for (const link of document.links) {
    for (const inner of link.querySelectorAll("[title]")) inner.removeAttribute("title");
    link.title = link.href;
  }
  addEventListener("contextmenu", (e) => {
    if (e.target.closest("a, img") || !getSelection().isCollapsed) return;
    e.preventDefault();
    nsh.postMessage("menu");
  });
  // A press gives the keys to the page, which has no use for them. The app has them back at once, or if words were
  // picked, when those are copied or another key is pressed.
  const back = () => nsh.postMessage("keys");
  addEventListener("mouseup", () => setTimeout(() => getSelection().isCollapsed && back()));
  addEventListener("copy", back);
  addEventListener("keydown", (e) => {
    if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
    e.preventDefault();
    back();
  });
})()`;

/** How high the pages were that were seen already, so that nothing moves when one is seen again. */
const heights = new Map<string, number>();

/** A page takes some milliseconds to tell its height. One that has not in this time never will. */
const PATIENCE = 5000;

/**
 * A letter as its sender laid it out, in the place of its words. The page runs nothing of its own, and loads only what
 * the user lets it. It goes from edge to edge of the paper, or lies `inset` among the words around it, as a picture does.
 * In the light the paper is seen where it has no color of its own.
 */
export function Original(props: { message: Message; inset?: boolean }) {
  /** Whoever sent it would think that it was opened. So it has no pictures as long as it only lies ready, and is loaded anew with them. */
  const bare = computed(
    () => pictured(props.message) && ahead().some(({ thread }) => thread.id === props.message.threadId),
  );
  const html = computed(() => engine.original(props.message.id, pictured(props.message) && !bare()));
  const high = signal<number | null>(null);
  const seen = signal(false);
  const words = () => laidOut(props.message) && turn(props.message);
  const begun = signal(false);
  effect(() => {
    if (!begun() || high() !== null) return;
    const late = setTimeout(words, PATIENCE);
    return () => clearTimeout(late);
  });
  let page!: ViewRef;
  // The page lets go of the keys as it is disabled, if only for a moment.
  const freed = signal(false);
  const free = () => {
    freed.set(true);
    requestAnimationFrame(() => freed.set(false));
  };
  const measured = (height: number) => {
    heights.set(props.message.id, height);
    if (props.inset) page.animateLayout(unfold);
    high.set(height);
    if (!bare()) seen.set(true);
  };
  return (
    <View
      ref={page}
      disabled={freed()}
      class={`transition-opacity duration-180 ${props.inset ? "overflow-hidden rounded-[8px]" : ""} ${seen() ? "" : "opacity-0"}`}
      style={{
        marginHorizontal: props.inset ? 0 : -desk().letter.margin,
        // Few pages are lower than the paper can be, so what comes after one is out of sight until it has found its
        // place. An inset one takes half of that, for the letter around it not to move away and come back.
        height: high() || heights.get(props.message.id) || desk().room.height / (props.inset ? 2 : 1),
      }}
    >
      {/* A page is only measured as it is loaded, so for another text size there is another one. */}
      <Each of={[fontScale()]} key={(size) => size}>
        {(size) => (
          <WebView
            class="flex-1"
            html={html()}
            javaScriptEnabled={false}
            injectedJavaScript={measure(size(), props.inset ? 0 : untracked(() => desk().letter.margin))}
            onMessage={({ data }) => {
              if (data === "menu") void Menu.popup(messageItems(props.message));
              else if (data === "keys") free();
              else measured(Number(data));
            }}
            scrollable={false}
            incognito
            allowNavigation={[]}
            onLoadStart={() => begun.set(true)}
            // The page goes nowhere itself: what it wanted to open opens in the browser. Without an address it broke down.
            onError={(e: { message: string; url?: string }) => (e.url ? openLink(e.url, props.message) : words())}
          />
        )}
      </Each>
    </View>
  );
}

/** What there is to know about a letter that is shown as it was sent: that its pictures were not loaded. */
export const Ways = (props: { of: Message; class?: string }) => (
  <If when={laidOut(props.of) && props.of.remoteImages && !pictured(props.of)}>
    <View class={`flex-row items-center gap-3 ${props.class ?? "mt-4"}`}>
      <Text class="shrink text-sm text-muted-foreground">{t("original.without")}</Text>
      <Button small icon="image" label={t("original.pictures")} onPress={() => showPictures(props.of)} />
    </View>
  </If>
);
