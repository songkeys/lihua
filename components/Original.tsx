import {
  computed,
  effect,
  fontScale,
  linkedSignal,
  type Point,
  platform,
  signal,
  Text,
  untracked,
  View,
  type ViewRef,
  WebView,
  type WebViewRef,
} from "nsh";
import { t } from "nsh/i18n";
import { printed } from "../src/find";
import { Here, isAt, MAIN, matches, query, went } from "../src/mail";
import { itemsAt } from "../src/menus";
import { engine, type Message } from "../src/native";
import { fileOf, look, type Picture, type Place, placeOf } from "../src/pictures";
import { laidOut, openLink, pictured, showPictures, turn } from "../src/reader";
import { Button } from "../ui/Button";
import { type Items, menuAt } from "../ui/Menu";
import { touch } from "../ui/touch";
import { unfold } from "./motion";
import { lying } from "./pile";

/** A picture as its page knows it: by the id of its file or by its address, and where on the page it is. */
type Printed = { from: string; about: string; at: Place };

/** What a page tells about itself, with what it is, since the one before it may still have had a word to say. */
type Told = { of: string } & (
  | {
      height: number;
      /** Whether pictures are still to come that nobody knows the height of. */
      open: boolean;
    }
  | { does: "keys" }
  /** All that it says, as far as one sees that. */
  | { does: "words"; text: string }
  /** Where that is on the page which one goes to of what is marked. */
  | { does: "there"; top: number; height: number }
  /** What lies under the pointer, and where that is on the page. */
  | { does: "menu"; link?: string; pictures: Printed[]; at: number; x: number; y: number }
  /** A picture is about to be looked at, and is. */
  | { does: "press" | "look"; pictures: Printed[]; at: number }
);

/** On a phone what is no wider than this stays as it is: a sign, a button. */
const SIGN = 96;
/** Where a page that shall not be scrolled is kept from it by its body, too. */
const walled = platform.os === "windows" || platform.os === "linux";

/**
 * Tells how high the page is, which is when it can be seen. Pictures that come after that open up where they belong, for
 * nothing to jump, or are just there if they come at once. One that is `bare` never gets them. It says how high it is
 * again with every picture and when it gets another width. Not when it only gets higher, or one that is as high as its
 * window would never stop. It is as much larger as all text is, but one that is too wide is made to fit. Its words keep
 * the `margin` of those above them, unless it is painted from edge to edge, and on a phone also then if it leaves them
 * none. In the dark one without a ground gets the white that it was written on. Every link says where it leads. It tells
 * which picture is pressed, and what is under the pointer that somebody wants a menu for, unless that is words, which
 * have the menu of the system. What it hears is which of its words to mark, and it tells them before that, for only it
 * knows how they stand there.
 */
const measure = (of: string, size: number, margin: number, bare: boolean) => `(() => {
  const tell = (what) => nsh.postMessage(JSON.stringify({ of: ${JSON.stringify(of)}, ...what }));
  const { documentElement: page, body } = document;
  for (const { style } of [page, body]) style.cssText += ";height:auto!important;min-height:0!important";
  page.style.setProperty("box-sizing", "border-box", "important");
  if (${touch}) {
    // iOS makes some words larger by itself, but not the lines that they stand in. All of the letter can be made larger.
    page.style.setProperty("-webkit-text-size-adjust", "100%", "important");
    document.querySelector("meta[name=viewport]").content += ",maximum-scale=1";
    page.style.setProperty("--margin", "${margin}px");
  }
  body.style.transformOrigin = "0 0";
  const none = "rgba(0, 0, 0, 0)";
  const white = "rgb(255, 255, 255)";
  const ground = [page, body].map((it) => getComputedStyle(it).backgroundColor).find((color) => color !== none);
  if (!ground) {
    const style = document.createElement("style");
    style.textContent = "@media (prefers-color-scheme: dark) { html { background-color: Canvas } }";
    document.head.append(style);
  }
  const inset = (by) => page.style.setProperty("padding-inline", by + "px", "important");
  const enlarge = (by) => {
    body.style.zoom = by;
    body.style.setProperty("--zoom", by);
  };
  // A long address or key goes on below if it has to, or all the other words would get small for it.
  const words = document.createTreeWalker(body, NodeFilter.SHOW_TEXT);
  while (words.nextNode())
    if (/[!-~]{${touch ? 25 : 40}}/.test(words.currentNode.data)) words.currentNode.parentElement.style.overflowWrap = "anywhere";
  const pictures = [...document.images];
  let width;
  let said = 0;
  /** Whether that goes from edge to edge in another color. White is one if only a thin strip of the ground were beside it. */
  const painted = (element, thin) => {
    const { left, right, height } = element.getBoundingClientRect();
    if (left > 4 || right < width - 4 || !height) return false;
    const { backgroundColor, backgroundImage } = getComputedStyle(element);
    if (backgroundImage !== "none") return true;
    return backgroundColor === white ? thin && (ground ?? white) !== white : backgroundColor !== none;
  };
  const range = document.createRange();
  /** Where a text is, if it is one that is seen. */
  const seen = (text) => {
    // Before macOS 14.4 a page cannot say whether something in it is.
    const shown = text.parentElement.checkVisibility?.({ checkOpacity: true, checkVisibilityCSS: true });
    if (!text.data.trim() || shown === false) return;
    range.selectNode(text);
    const box = range.getBoundingClientRect();
    if (box.width > 1 && box.height > 4 && box.left >= 0) return box;
  };
  const lacking = (margin) => {
    const words = document.createTreeWalker(body, NodeFilter.SHOW_TEXT);
    let least = margin;
    while (words.nextNode()) least = Math.min(least, seen(words.currentNode)?.left ?? margin);
    const lack = margin - least;
    const close = ${touch} && least < 6;
    return close || ![...body.querySelectorAll("*")].some((it) => painted(it, lack < 8)) ? lack : 0;
  };
  /** Pictures that are still to come: the room there is for each until then, and its own style. And those that open up. */
  const late = new Map();
  /** What was made narrower, with the style that it had. */
  const changed = new Map();
  const change = (it, style) => {
    if (!changed.has(it)) changed.set(it, it.style.cssText);
    for (const name in style) it.style.setProperty(name, style[name], "important");
  };
  const asDrawn = () => {
    for (const [it, style] of changed) {
      if (late.has(it)) continue;
      it.style.cssText = style;
      changed.delete(it);
    }
  };
  /** How wide all of it is. On Windows and Linux nothing shows beyond the body, so that gets as wide as what is in it. */
  const extent = () => {
    const wide = body.scrollWidth;
    if (${walled} && wide > body.clientWidth) change(body, { "box-sizing": "border-box", "min-width": wide + "px" });
    return page.scrollWidth;
  };
  /** A picture that is too wide gets smaller by itself then, in the shape that it has. */
  const shrinks = (it) => {
    const { width, height, maxWidth } = getComputedStyle(it);
    // Before iOS 16.4 a page can only say what stands in the tag itself.
    const set = it.computedStyleMap?.();
    const auto = (name) => (set ? set.get(name).value === "auto" : !it.getAttribute(name) && !it.style[name]);
    const style = { "min-width": 0, "min-height": 0 };
    if (!maxWidth.includes("%")) style["max-width"] = maxWidth === "none" ? "100%" : "min(100%," + maxWidth + ")";
    // One that is still to come has no shape yet. Until then it is as high as what is written in its place.
    if (!it.naturalWidth && auto("height")) return style;
    // One that was only told how high to be would get as wide as it is by itself.
    if (auto("width") && !auto("height")) style.width = width;
    return { ...style, height: "auto", "aspect-ratio": parseFloat(width) + "/" + parseFloat(height) };
  };
  /**
   * What is as wide as a window on a computer gets the same share of a phone's, and so do the margins in it, for the
   * words to keep their size. They take more lines then, and there has to be room for those. Gmail does the like.
   */
  const narrow = () => {
    const wide = extent();
    if (wide <= width + 1) return;
    const less = (margin) => Math.max(16, (margin * width) / wide) + "px";
    const narrower = (it) => {
      const own = it.offsetWidth;
      const now = getComputedStyle(it);
      // Before iOS 16.4 a page cannot say what was set, and what only came of the rest.
      const set = it.computedStyleMap?.();
      const style = {};
      if (parseFloat(now.minWidth) > ${SIGN}) style["min-width"] = 0;
      if (parseFloat(now.paddingLeft) > 16) style["padding-left"] = less(parseFloat(now.paddingLeft));
      if (parseFloat(now.paddingRight) > 16) style["padding-right"] = less(parseFloat(now.paddingRight));
      const says = [...it.childNodes].some((node) => node.data?.trim());
      if (says && parseFloat(now.lineHeight) < 0.95 * parseFloat(now.fontSize)) style["line-height"] = "normal";
      if (now.display === "block" && now.overflow === "visible" && set?.get("height").unit === "px")
        Object.assign(style, { height: "auto", "min-height": now.height });
      // One that was as wide as its cells were told to be is not to take all there is.
      if (it.matches("table")) Object.assign(style, { "table-layout": "auto", "max-width": own + "px" });
      if (set && set.get("width").unit !== "px") return style;
      if (it.matches("tr, col")) style.width = "auto";
      else if (it.matches("td, th")) style.width = (100 * own) / it.closest("table").offsetWidth + "%";
      else if (own > ${SIGN}) {
        style["box-sizing"] = "border-box";
        if (now.display === "block") Object.assign(style, { width: "auto", "max-width": own + "px" });
        else style.width = "min(100%," + own + "px)";
      }
      return style;
    };
    const all = [body, ...body.querySelectorAll("*:not(img)")];
    const styles = all.map(narrower);
    all.forEach((it, i) => change(it, styles[i]));
    if (extent() <= width + 1) return;
    const breaks = all.map((it) => ({ nowrap: "normal", pre: "pre-wrap" })[getComputedStyle(it).whiteSpace]);
    all.forEach((it, i) => breaks[i] && change(it, { "white-space": breaks[i] }));
  };
  const fit = () => {
    // Not innerWidth, which on Android grows with what is too wide.
    width = page.clientWidth;
    asDrawn();
    enlarge(${size});
    // With this the body also holds what its sender put somewhere on the page, over nothing.
    body.style.transform = "scale(1)";
    inset(0);
    // Nor for a picture that is wider than the paper. It gets smaller by itself, unless a table keeps it that wide.
    const most = ${touch} && extent() > width + 1 ? ${SIGN} : width;
    const wide = pictures.filter((it) => !late.has(it) && it.getBoundingClientRect().width > most);
    const styles = wide.map(shrinks);
    wide.forEach((it, i) => change(it, styles[i]));
    if (${touch}) narrow();
    // One that is too wide as it is has little room to give away.
    const lack = ${margin} && lacking(extent() > width ? 16 : ${margin});
    inset(lack);
    const share = () => {
      const wide = extent();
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
  };
  const high = (it) => (parseFloat(getComputedStyle(it).height) || 0) + "px";
  const wait = (it) => {
    late.set(it, [high(it), it.style.cssText]);
    it.style.setProperty("height", high(it), "important");
    it.style.setProperty("opacity", "0", "important");
  };
  const say = () => tell({ height: said, open: [...late.values()].some(([height]) => height === "0px") });
  const refit = () => {
    fit();
    say();
  };
  const came = ({ target, type }) => {
    const [height, style] = late.get(target) ?? [];
    if (height) target.style.cssText = style;
    late.delete(target);
    refit();
    if (!height || type === "error" || performance.now() < 150) return;
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    // It is uncovered from its top, and let alone until then. What is important is not animated.
    const all = high(target);
    const how = { objectFit: "cover", objectPosition: "top" };
    const open = [{ height, opacity: 0, ...how }, { height: all, opacity: 1, ...how }];
    late.set(target, [all]);
    if (changed.has(target)) target.style.setProperty("height", "auto");
    target.animate(open, { duration: 260, easing: "ease-out" }).finished.then(() => {
      late.delete(target);
      refit();
    });
  };
  fit();
  for (const it of pictures) if (${bare} ? !it.naturalWidth : !it.complete) wait(it);
  say();
  addEventListener("resize", () => width !== page.clientWidth && refit());
  if (${!bare}) for (const on of ["load", "error"]) document.addEventListener(on, came, true);
  document.addEventListener("toggle", refit, true);
  document.fonts.addEventListener("loadingdone", refit);
  // The words do not wait for fonts from elsewhere.
  for (const sheet of document.querySelectorAll("link")) sheet.media = "all";
  for (const link of document.links) {
    for (const inner of link.querySelectorAll("[title]")) inner.removeAttribute("title");
    link.title = link.href;
  }
  /** The pictures that are more than a sign or a line, and which of them is under the pointer. */
  const shown = (it) => {
    const large = pictures.filter((one) => {
      const { width, height } = one.getBoundingClientRect();
      return Math.min(width, height) >= 48 && one.naturalWidth > 2;
    });
    const at = large.indexOf(it);
    // By itself if it is a link. The others go through all that are none.
    const linked = (one) => one.closest("a[href], [usemap]");
    const all = linked(it) ? [it].filter(() => at >= 0) : large.filter((one) => !linked(one));
    return {
      at: all.indexOf(it),
      pictures: all.map((one) => {
        const { x, y, width, height } = one.getBoundingClientRect();
        const from = /^data:[^,]*;file=([^;,]+)/.exec(one.src)?.[1] ?? one.src;
        return { from, about: one.alt, at: { x, y, width, height } };
      }),
    };
  };
  const free = (it) => !it.closest("a[href], [usemap]") && shown(it).at >= 0;
  addEventListener("mouseover", ({ target }) => free(target) && (target.style.cursor = "zoom-in"));
  /** Whether words were picked before this press, which picks what is under it. */
  let picked = false;
  addEventListener("mousedown", ({ target, button }) => {
    picked = !getSelection().isCollapsed;
    if (!button && free(target)) tell({ does: "press", ...shown(target) });
  });
  addEventListener("click", ({ target }) => free(target) && tell({ does: "look", ...shown(target) }));
  addEventListener("contextmenu", (e) => {
    const link = e.target.closest("a[href]")?.href;
    const what = shown(e.target);
    if (link || what.at >= 0 ? picked : !getSelection().isCollapsed) return;
    e.preventDefault();
    getSelection().empty();
    tell({ does: "menu", link, x: e.clientX, y: e.clientY, ...what });
  });
  // A press gives the keys to the page, which has no use for them. The app has them back at once, or if words were
  // picked, when those are copied or another key is pressed.
  const back = () => tell({ does: "keys" });
  addEventListener("mouseup", () => setTimeout(() => getSelection().isCollapsed && back()));
  addEventListener("copy", back);
  addEventListener("keydown", (e) => {
    if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
    e.preventDefault();
    back();
  });
  /** The texts that are seen, and where each of them begins in all that the page says. */
  let texts;
  const block = (it) => (getComputedStyle(it).display === "inline" ? block(it.parentElement) : it);
  const read = () => {
    texts = [];
    let all = "";
    let last;
    const nodes = document.createTreeWalker(body, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT);
    while (nodes.nextNode()) {
      const node = nodes.currentNode;
      if (node.nodeName === "BR") all += "\\n";
      if (node.nodeType !== Node.TEXT_NODE) continue;
      if (!node.data.trim()) all += " ";
      if (!seen(node)) continue;
      if (last !== (last = block(node.parentElement))) all += "\\n\\n";
      texts.push({ node, from: all.length });
      all += node.data;
    }
    tell({ does: "words", text: all });
    // They are marked in the colors that those of other letters are.
    const style = document.createElement("style");
    const marked = (color) =>
      "::highlight(found) { background-color: rgb(" + color + " / 0.25) }" +
      "::highlight(there) { background-color: rgb(" + color + " / 0.55) }";
    style.textContent = marked("251 191 36") + "@media (prefers-color-scheme: dark) {" + marked("217 119 6") + "}";
    document.head.append(style);
  };
  /** Marks nothing else. WebKit draws what is put into one that it knows, and not a new one in its place. */
  const mark = (name, ranges) => {
    // Before macOS 14.2 a page cannot mark anything, but one still goes there.
    if (!CSS.highlights) return;
    if (!CSS.highlights.has(name)) CSS.highlights.set(name, new Highlight());
    const marks = CSS.highlights.get(name);
    marks.clear();
    for (const range of ranges) marks.add(range);
  };
  addEventListener("message", ({ data }) => {
    const { ranges, current } = JSON.parse(data);
    if (!texts) read();
    const all = ranges.map(([start, end]) => {
      const range = document.createRange();
      const [first, last] = [start, end - 1].map((at) => texts.findLast(({ from }) => from <= at));
      range.setStart(first.node, start - first.from);
      range.setEnd(last.node, end - last.from);
      return range;
    });
    const [there] = current < 0 ? [] : all.splice(current, 1);
    mark("found", all);
    mark("there", there ? [there] : []);
    if (!there) return;
    const { top, height } = there.getBoundingClientRect();
    tell({ does: "there", top, height });
  });
})()`;

/**
 * A page that somebody made, as high as it says. It runs nothing of its own. It is only measured as it is loaded, so for
 * another text size there is another one.
 */
export const Made = (props: {
  ref?: (view: WebViewRef) => void;
  html: string;
  /** What it is, for what it tells. */
  of: string;
  margin?: number;
  bare?: boolean;
  onTell: (what: Told) => void;
  onLoadStart?: () => void;
  onError?: (e: { message: string; url?: string }) => void;
}) => (
  <Each of={[fontScale()]} key={(size) => size}>
    {(size) => (
      <WebView
        ref={props.ref}
        class="flex-1"
        html={props.html}
        // Android and Windows run no script then, not ours either. The page has none left in it, and its policy forbids
        // any.
        javaScriptEnabled={platform.os === "android" || platform.os === "windows"}
        injectedJavaScript={measure(props.of, size(), props.margin ?? 0, props.bare ?? false)}
        onMessage={({ data }) => {
          const what = JSON.parse(data) as Told;
          if (what.of === props.of) props.onTell(what);
        }}
        scrollable={false}
        incognito
        allowNavigation={[]}
        onLoadStart={props.onLoadStart}
        onError={props.onError}
      />
    )}
  </Each>
);

/** How high the pages were that were seen already, so that nothing moves when one is seen again. */
const heights = new Map<string, number>();

/** A page takes some milliseconds to tell its height. One that has not in this time never will. */
const PATIENCE = 5000;

/**
 * A letter as its sender laid it out, in the place of its words. The page runs nothing of its own, and loads only what
 * the user lets it. It goes from edge to edge of the paper, or lies `inset` among the words around it, as a picture does.
 * In the light the paper is seen where it has no color of its own. Another letter may take its place in the same web view.
 */
export function Original(props: { message: Message; inset?: boolean }) {
  const at = Here();
  const id = computed(() => props.message.id);
  /**
   * Whoever sent it would think that it was opened. So it has no pictures as long as it only lies ready, and is loaded
   * anew with them while one reads it already.
   */
  const bare = computed(
    () =>
      at === MAIN &&
      pictured(props.message) &&
      lying().some(({ open, since }) => open?.thread.id === props.message.threadId && since === undefined),
  );
  const html = computed(() => engine.original(id(), pictured(props.message) && !bare()));
  const high = linkedSignal<number | null>(() => (id(), null));
  const words = () => laidOut(props.message) && turn(props.message);
  const begun = linkedSignal(() => (id(), false));
  effect(() => {
    if (!begun() || high() !== null) return;
    const late = setTimeout(words, PATIENCE);
    return () => clearTimeout(late);
  });
  let page!: ViewRef;
  let view!: WebViewRef;
  /** What is looked for is marked where the list is that has it. */
  const marks = computed(() => {
    if (at !== MAIN) return null;
    const told = printed().has(id());
    if (high() === null || (query() === null && !told)) return null;
    const found = told ? matches().filter(({ message }) => message === id()) : [];
    return JSON.stringify({ ranges: found.map(({ start, end }) => [start, end]), current: found.findIndex(isAt) });
  });
  const mark = () => marks() && view.postMessage(marks()!);
  effect(() => {
    went();
    mark();
  });
  effect(() => {
    if (at !== MAIN) return;
    const one = id();
    return () => printed.update((all) => new Map([...all].filter(([other]) => other !== one)));
  });
  /** The place that one goes to comes into view, and then the page is left where it is. */
  const there = signal({ top: 0, height: 0 });
  let place!: ViewRef;
  let last = 0;
  const come = (top: number, height: number) => {
    if (last === went()) return;
    last = went();
    there.set({ top, height });
    place.reveal({ vertical: "center" });
  };
  // Few pages are lower than the paper can be, so what comes after one is out of sight until it has found its place. An
  // inset one takes half of that, for the letter around it not to move away and come back.
  const most = () => heights.get(id()) ?? at.desk().room.height / (props.inset ? 2 : 1);
  const picture = ({ from, about, at }: Printed): Picture => ({
    from: props.message.attachments.find(({ id }) => id === from) ?? from,
    about,
    place: async () => {
      const there = await placeOf(page);
      return there && { ...at, x: there.x + at.x, y: there.y + at.y };
    },
  });
  const told = (what: Told) => {
    if ("open" in what) return measured(what.height, what.open);
    if (what.does === "keys") return view.blur();
    if (what.does === "words") return printed.update((all) => new Map([...all, [id(), what.text]]));
    if (what.does === "there") return come(what.top, what.height);
    const all = what.pictures.map(picture);
    const closer = () => look({ all, at: what.at, window: at.window });
    if (what.does === "look") closer();
    else if (what.does === "menu") void open(what, itemsAt(at, props.message, what.link, all[what.at], closer));
    // One from the web is on its way by the time that the button is let go.
    else void fileOf(all[what.at]).catch(() => {});
  };
  const open = async (on: Point, items: Items) => {
    const there = await placeOf(page);
    if (there) menuAt({ x: there.x + on.x, y: there.y + on.y }, items, at.window);
  };
  const measured = (height: number, open: boolean) => {
    // The same letter may have been loaded anew.
    if (high() !== null) mark();
    if (props.inset) page.animateLayout(unfold);
    high.set(open ? Math.max(height, most()) : height);
    if (!open) heights.set(id(), height);
  };
  return (
    <View
      ref={page}
      // The page before it goes at once.
      class={`${props.inset ? "overflow-hidden rounded-[8px]" : ""} ${high() === null ? "opacity-0" : "transition-opacity duration-180"}`}
      style={{ marginHorizontal: props.inset ? 0 : -at.desk().letter.margin, height: high() || most() }}
    >
      <View ref={place} class="pointer-events-none absolute inset-x-0" style={there()} />
      <Made
        ref={(it) => (view = it)}
        html={html()}
        of={id()}
        margin={props.inset ? 0 : untracked(() => at.desk().letter.margin)}
        bare={bare()}
        onTell={told}
        onLoadStart={() => begun.set(true)}
        // It goes nowhere itself: what it wanted to open opens in the browser. Without an address it broke down.
        onError={(e) => (e.url ? openLink(e.url, props.message) : words())}
      />
    </View>
  );
}

/**
 * An empty page, out of sight. The system has programs of its own for pages, which start with the first web view and end
 * with the last. As long as this one is there, a letter is seen in half the time, which it has while it comes in.
 */
export const Awake = () => (
  <WebView
    class="pointer-events-none absolute size-px opacity-0"
    html="<p></p>"
    javaScriptEnabled={false}
    incognito
    accessibilityElementsHidden
  />
);

/** What there is to know about a letter that is shown as it was sent: that its pictures were not loaded. */
export const Ways = (props: { of: Message; class?: string }) => (
  <If when={laidOut(props.of) && props.of.remoteImages && !pictured(props.of)}>
    <View class={`flex-row items-center gap-3 ${props.class ?? "mt-4"}`}>
      <Text class="shrink text-sm text-muted-foreground">{t("original.without")}</Text>
      <Button small icon="image" label={t("original.pictures")} onPress={() => showPictures(props.of)} />
    </View>
  </If>
);
