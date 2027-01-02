// Li Hua's stamps. The same person always writes with the same one, so letters are known by it at a glance. What is drawn
// on it the engine knows, since it shows that in notifications too.
import { engine, type Inks } from "../src/native";

// The edge: teeth 7 apart, cut as half circles.
const EDGE =
  "M4 4h1.3" +
  "a2.2 2.2 0 0 0 4.4 0h2.6".repeat(15) +
  "a2.2 2.2 0 0 0 4.4 0H116v1.3" +
  "a2.2 2.2 0 0 0 0 4.4v2.6".repeat(19) +
  "a2.2 2.2 0 0 0 0 4.4V144h-1.3" +
  "a2.2 2.2 0 0 0 -4.4 0h-2.6".repeat(15) +
  "a2.2 2.2 0 0 0 -4.4 0H4v-1.3" +
  "a2.2 2.2 0 0 0 0 -4.4v-2.6".repeat(19) +
  "a2.2 2.2 0 0 0 0 -4.4Z";

/** Below the picture, the initial of whose stamp it is. */
function signed(letter: string, [ink, , , , paper]: Inks) {
  // The digits of Georgia hang below the line.
  const [font, size, y] = letter < "A" || letter > "⺀" ? ["Songti SC", 42, 128] : ["Georgia", 46, 129.3];
  return `<path d="M10 92h100v46H10Z" fill="${ink}"/>
<text x="60" y="${y}" text-anchor="middle" font-size="${size}" font-weight="900" font-family="${font}, serif" fill="${paper}">${letter}</text>`;
}

/** How much of red, green and blue is in every shade from the darkest ink to the paper. */
const shades = (inks: string[]) =>
  [1, 3, 5].map((at) => inks.map((ink) => (parseInt(ink.slice(at, at + 2), 16) / 255).toFixed(3)).join(" "));

const GREY = ".3 .59 .11 0 0";
/**
 * A photo, printed in the inks of a stamp. What is lighter or darker than its
 * surroundings counts more than how light the photo is, so that a dark one and
 * a pale one come out alike.
 */
function printed(photo: string, [ink, second, wash, , paper]: Inks) {
  const [red, green, blue] = shades([ink, second, wash, paper]);
  return `<filter id="p" x="0" y="0" width="1" height="1" color-interpolation-filters="sRGB">
<feColorMatrix values="${GREY} ${GREY} ${GREY} 0 0 0 1 0" result="grey"/>
<feGaussianBlur stdDeviation="22"/>
<feColorMatrix values="1 0 0 0 0 0 1 0 0 0 0 0 1 0 0 0 0 0 0 1" result="around"/>
<feComposite in="grey" in2="around" operator="arithmetic" k2="2.7" k3="-1.95" k4=".25"/>
<feComponentTransfer><feFuncR type="table" tableValues="${red}"/><feFuncG type="table" tableValues="${green}"/><feFuncB type="table" tableValues="${blue}"/></feComponentTransfer>
</filter>
<g filter="url(#p)"><rect x="10" y="10" width="100" height="128" fill="#fff"/>
<image x="10" y="10" width="100" height="128" preserveAspectRatio="xMidYMid slice" href="${photo}"/></g>`;
}

/**
 * The stamp of whoever has this address, as an SVG: with a photo of them, or
 * with a picture and the initial of their name. For a logo the place of the
 * picture stays empty.
 */
export function stamp(by: string, letter: string, on?: { photo?: string; logo?: string } | null) {
  const { inks, picture } = engine.stamp(by);
  const [ink, , , , paper] = inks;
  const print = on?.photo
    ? printed(on.photo, inks)
    : by
      ? `${on?.logo ? "" : `<g transform="translate(0 -3)">${picture}</g>`}${signed(letter, inks)}`
      : // The user knows whose this is.
        `<g transform="translate(60 74) scale(1.3) translate(-60 -61)">${picture}</g>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="128" height="156" viewBox="-4 -2 128 156">
<defs>
<clipPath id="c"><rect x="11" y="11" width="98" height="126"/></clipPath>
<filter id="s" x="-10%" y="-10%" width="120%" height="125%"><feGaussianBlur stdDeviation="1.5"/></filter>
</defs>
<path d="${EDGE}" transform="translate(0 2)" fill="#0d1c2e" opacity=".34" filter="url(#s)"/>
<path d="${EDGE}" fill="#fffcf2"/>
<g clip-path="url(#c)">
<rect x="10" y="10" width="100" height="128" fill="${paper}"/>
${print}
<rect x="11.7" y="11.7" width="96.6" height="124.6" fill="none" stroke="${ink}" stroke-width="1.4"/>
</g></svg>`;
}

/** Only what is drawn on that stamp, as a square, which is all there is room for where it is small. */
export function drawn(by: string) {
  const { inks, picture } = engine.stamp(by);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96" viewBox="16.5 11 87 87">
<rect x="10" y="10" width="100" height="100" fill="${inks[4]}"/>${picture}</svg>`;
}

/** The cat of the postmark, for the upper half of a circle of 46 around (50, 50), in the ink of what it is set in. */
export const engraving = `<path fill="none" stroke="currentColor" stroke-width="2.2" stroke-linejoin="round"
    d="M29 34Q28 30 30 27L31 15 42 21Q50 19 58 21L69 15 70 27Q72 30 71 34
       M24 41.5C20 41.5 22 37 25 35Q30 31.8 35 36C38 38 37 41.5 35 41.5Z
       M76 41.5C80 41.5 78 37 75 35Q70 31.8 65 36C62 38 63 41.5 65 41.5Z
       M35 29Q40 32.5 44 30M56 30Q60 32.5 65 29
       M47.4 35H52.6L50 37.4Z
       M44.5 20.7L46 24.8M50 20V26M55.5 20.7L54 24.8"/>
  <path fill="none" stroke="currentColor" stroke-width="1.8"
    d="M27 41V38M32 41V38M68 41V38M73 41V38
       M18 26L26 29M82 26L74 29M14 33L23 32.5M86 33L77 32.5"/>`;
