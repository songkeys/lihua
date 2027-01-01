import { colorScheme, createAnimatedValue, effect, type JSX, View, type ViewStyle } from "nsh";
import { tinted } from "../src/colors";
import { tint } from "../src/prefs";
import { bring, slide } from "./motion";

/**
 * What letters are set in. The hair between the characters keeps macOS from leaving half a space more after Chinese
 * punctuation in this face.
 */
export const serif = "font-letter tracking-[0.005px]";
/**
 * How a letter and the small print under it are set, while they are written and afterwards. A text view takes the height of
 * its lines from here only, and not from the theme as the editor does.
 */
export const typeset = { letter: `${serif} text-lg/[26px]`, small: `${serif} text-base/[22px]` };

/** What came is on white paper, what goes out on blue. Under a page that has a white of its own it is `plain`. */
export const paper = {
  white: "bg-paper bg-linear-124 from-paper from-26% to-paper-low",
  plain: "bg-paper",
  blue: "bg-blue bg-linear-124 from-blue from-20% to-blue-low",
};

/** A sheet that stands on the keyboard goes on behind it: where a phone on its side has its camera there are no keys. */
export const Behind = (props: { class: string }) => (
  <View class={`pointer-events-none absolute inset-x-0 top-full h-[480px] ${props.class}`} />
);

const shade = (steps: [string, number][], ink: string, edge: string) => {
  const part = (share: number) =>
    tinted(ink, tint()) +
    Math.round(share * 255)
      .toString(16)
      .padStart(2, "0");
  return [edge, ...steps.map(([place, share]) => `${place} ${part(share)}`)].join(", ");
};

/** Paper on the desk: a dark line where it touches, wider and softer shade below. Its cut edge takes the light. */
export const lying = () =>
  colorScheme() === "dark"
    ? shade(
        [
          ["0px 1px 1px", 0.42],
          ["0px 3px 7px -1px", 0.26],
          ["0px 15px 24px -12px", 0.34],
          ["0px 34px 64px -18px", 0.56],
        ],
        "#00060e",
        `inset 0px 1px 0px ${tinted("#d5eaff38", tint())}`,
      )
    : shade(
        [
          ["0px 1px 1px", 0.24],
          ["0px 3px 7px -1px", 0.11],
          ["0px 15px 24px -12px", 0.14],
          ["0px 34px 64px -18px", 0.22],
        ],
        "#1b3044",
        "inset 0px 1px 1px rgb(255 255 255 / 0.95)",
      );

/** The blue sheet a letter is answered on. It lies a little turned under it, and straight once it is `out` to be used. */
export function Blue(props: { out?: boolean; children?: JSX.Element }) {
  const turned = createAnimatedValue(props.out ? 0 : 1.4);
  effect(() => bring(turned, props.out ? 0 : 1.4, slide));
  return (
    <View
      class={`absolute inset-0 rounded-[8px] ${paper.blue}`}
      style={{ boxShadow: lying(), transform: [{ rotateZ: turned }] }}
    >
      {props.children}
    </View>
  );
}

/** A sheet of paper that lies on the desk. */
export const Sheet = (props: { class?: string; style?: ViewStyle; children?: JSX.Element }) => (
  <View class={`rounded-[8px] ${paper.white} ${props.class ?? ""}`} style={{ ...props.style, boxShadow: lying() }}>
    {props.children}
  </View>
);
