import { colorScheme, createAnimatedValue, effect, type JSX, View, type ViewStyle } from "nsh";
import { bring, slide } from "./motion";

/**
 * What letters are set in. The hair between the characters keeps macOS from leaving half a space more after Chinese
 * punctuation in this face.
 */
export const serif = "font-letter tracking-[0.005px]";

/** What came is on white paper, what goes out on blue. Under a page that has a white of its own it is `plain`. */
export const paper = {
  white: "bg-paper bg-linear-124 from-paper from-26% to-paper-low",
  plain: "bg-paper",
  blue: "bg-blue bg-linear-124 from-blue from-20% to-blue-low",
};

const shade = (steps: [string, number][], ink: string, edge: string) =>
  [edge, ...steps.map(([place, share]) => `${place} rgb(${ink} / ${share})`)].join(", ");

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
        "0 6 14",
        "inset 0px 1px 0px rgb(213 234 255 / 0.22)",
      )
    : shade(
        [
          ["0px 1px 1px", 0.24],
          ["0px 3px 7px -1px", 0.11],
          ["0px 15px 24px -12px", 0.14],
          ["0px 34px 64px -18px", 0.22],
        ],
        "27 48 68",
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
