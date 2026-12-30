import { colorScheme, createAnimatedValue, effect, type JSX, reduceMotion, Shader, signal, windowSize } from "nsh";
import { tinted } from "../src/colors";
import { desk } from "../src/desk";
import { tint } from "../src/prefs";
import { daysAgo } from "../src/text";
import { DESK } from "./light";
import { bring, drift } from "./motion";

// The light changes from the first of these hours to the last. All night long it is that of the moon, so that a night
// takes no time when the light goes on to another day.
const FIRST = 5;
const LAST = 19;
const DAY = LAST - FIRST;

/** How far the light of the day has come by a time, in hours. */
const passed = (at: number) => {
  const time = new Date(at);
  return Math.min(Math.max(time.getHours() + time.getMinutes() / 60, FIRST), LAST) - FIRST;
};

/** When it is like that the next time. Days are added up, so that the light never runs back as one begins. */
const next = (light: number, from: number) => light + DAY * Math.ceil((from - light) / DAY);

const clock = signal(passed(Date.now()));
setInterval(() => clock.set(next(passed(Date.now()), clock())), 5 * 60_000);

/** The time the user has in mind, if it is not now. */
const inMind = signal<number | null>(null);

/** Shows the desk in the light of another time, or in that of now again. The way to another day is by night. */
export const lightOf = (at?: number) =>
  inMind.set(at === undefined ? null : next(passed(at), daysAgo(at) ? next(0, clock()) : clock()));

/** Through the day: how far the light leans over (to the left as it falls), and how strong it is. */
const sky: [hour: number, lean: number, sun: number][] = [
  [FIRST, 0.26, 0.8],
  // The moon goes down on one side, and the sun comes up on the other.
  [5.9, 0.4, 0.15],
  [6.1, -0.6, 0.15],
  [8, -0.42, 1],
  // Never quite upright: a window that lies there square looks like a table.
  [12, -0.16, 1],
  [12.1, 0.16, 1],
  [16, 0.32, 1],
  [18, 0.5, 1],
  [18.5, 0.6, 0.15],
  // The moon is up by the time that "tonight" stands for.
  [LAST, 0.26, 0.8],
];

/** The colours of the hour on a blue desk: that, what is out of the light's reach, the light on it, and that of the window. */
type Hour = [hour: number, desk: string, edge: string, light: string, beam: string];
const days: Record<"light" | "dark", Hour[]> = {
  light: [
    [FIRST, "#ccd8ee", "#adbfe0", "#f7faff", "#e9f1ff"],
    [7, "#e0e6f3", "#bfcce3", "#fff6f3", "#ffdfcd"],
    [9, "#dce8f3", "#b8cde2", "#fffdfb", "#ffefdb"],
    [12, "#dbe8f4", "#b4cce3", "#ffffff", "#ffffff"],
    [16, "#dbe8f4", "#b4cce3", "#ffffff", "#fff4e4"],
    [18, "#dfe2f1", "#bfc6de", "#fff3ef", "#ffd9ba"],
    [LAST, "#ccd8ee", "#adbfe0", "#f7faff", "#e9f1ff"],
  ],
  dark: [
    [FIRST, "#121a2b", "#080c17", "#3d4c66", "#6a8bc8"],
    [7, "#1a222f", "#0d131d", "#535466", "#c46c60"],
    [9, "#1a2532", "#0c141f", "#48576b", "#bf664a"],
    [12, "#1a2634", "#0c1521", "#43586f", "#6b7b8c"],
    [16, "#1a2634", "#0c1521", "#43586f", "#6b7b8c"],
    [18, "#1c212d", "#0e111a", "#5a5058", "#c0673d"],
    [LAST, "#121a2b", "#080c17", "#3d4c66", "#6a8bc8"],
  ],
};

/**
 * How bright the pool of light is, since paper has to be brighter still, and the light of the window, since words have
 * to be read in it, and how much that loses on its way across the desk.
 */
const strength = {
  light: { pool: 0.67, shaft: 0.94, fall: 0.1, grain: 0.014 },
  dark: { pool: 0.47, shaft: 0.75, fall: 0.9, grain: 0.012 },
};

/**
 * The desk everything lies on. Its light is that of the hour and falls on `at`. On all of it falls the light of the
 * window once it is `clear`, and while the user has another time in mind.
 */
export function Daylight(props: { at: { x: number; y: number }; clear: boolean; children?: JSX.Element }) {
  const time = createAnimatedValue(clock());
  effect(() => bring(time, inMind() ?? clock(), drift));
  const light = time.mod(DAY);
  const x = createAnimatedValue(props.at.x);
  const y = createAnimatedValue(props.at.y);
  effect(() => {
    bring(x, props.at.x, drift);
    bring(y, props.at.y, drift);
  });
  const flood = createAnimatedValue(props.clear ? 1 : 0);
  // It comes in slowly on a clear desk, as when a cloud has passed, and is out of the way at once.
  effect(() => {
    const [to, duration] = props.clear ? [1, 1400] : inMind() === null ? [0, 320] : [1, 600];
    if (reduceMotion()) flood.set(to);
    else void flood.timing(to, { duration, easing: "easeInOut" });
  });
  const scheme = () => (colorScheme() === "dark" ? "dark" : "light");
  const by = (part: 1 | 2 | 3 | 4) => {
    const day = days[scheme()];
    return light.interpolate({
      inputRange: day.map(([at]) => at - FIRST),
      outputRange: day.map((now) => tinted(now[part], tint())),
    });
  };
  const over = (part: 1 | 2) =>
    light.interpolate({ inputRange: sky.map(([at]) => at - FIRST), outputRange: sky.map((now) => now[part]) });
  return (
    <Shader
      class="flex-1 bg-desk"
      source={DESK}
      uniforms={{
        desk: by(1),
        edge: by(2),
        light: by(3),
        beam: by(4),
        at: [x, y],
        reach: Math.max(420, windowSize().height * 0.56),
        words: [desk().said.left + desk().said.width / 2, desk().rest - desk().fold / 2 - desk().above - 38],
        lean: over(1),
        sun: over(2),
        ...strength[scheme()],
        flood,
      }}
    >
      {props.children}
    </Shader>
  );
}
