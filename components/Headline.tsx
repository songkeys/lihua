import { announce, computed, createMotion, Text, untracked, View } from "nsh";
import { t } from "nsh/i18n";
import { desk } from "../src/desk";
import { goThrough } from "../src/letters";
import { allDone, arriving, counts, go, home, onTheWay, page, query, rows, tidied, waiting } from "../src/mail";
import { assistant, moment, spaced } from "../src/text";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";

/** Whether there is no letter on the page one looks at. A page is empty once the last letter has come to where it goes. */
export const nothing = computed<boolean>((before = false) =>
  onTheWay() ? before : !rows().length && query() === null && page() !== "activity",
);

/** Something worth doing, as a sentence that leads there. */
type Lead = { text: string; run: () => void };

/** What is left to do once the inbox is empty: one thing at most, for whoever is through with it to have that. */
function lead(): Lead | null {
  if (!home() || arriving()) return null;
  if (waiting().length) return { text: t("waiting.title", { count: waiting().length }), run: goThrough };
  if (tidied().length) {
    const agents = new Set(tidied().map(({ agent }) => agent));
    const agent = agents.size > 1 ? t("agents") : assistant(tidied()[0].agent);
    return {
      text: spaced(t("tidied.title", { agent, count: tidied().length })),
      run: () => go("activity"),
    };
  }
  return counts().back ? null : { text: t("desk.clear.note"), run: () => go("done") };
}

function note() {
  const back = counts().back;
  if (back && (home() || page() === "later")) return t("desk.back", { time: moment(back, true) });
  return home() ? "" : t(`aside.${page() as "done"}`);
}

function title() {
  if (arriving() && home()) return t("arriving");
  return t(home() && !allDone() ? "empty.inbox.else" : `empty.${page()}`);
}

/** What is said of a page without a letter, over the cat that has the desk to itself. */
export const Headline = () => (
  <Each of={nothing() ? [page()] : []} key={(page) => page}>
    {() => <Said />}
  </Each>
);

function Said() {
  const { opacity } = createMotion({ enter: "fadeIn", duration: 260 });
  // It would not be read out by itself.
  announce(untracked(title));
  return (
    <View
      class="pointer-events-box-none absolute items-center gap-2"
      style={{
        left: desk().said.left,
        width: desk().said.width,
        bottom: desk().height - desk().rest + desk().fold / 2 + desk().above,
        opacity,
      }}
    >
      <Text
        role="header"
        maxFontSizeMultiplier={1.25}
        class="text-center text-3xl font-semibold tracking-[-0.02em] text-foreground"
      >
        {title()}
      </Text>
      <If
        when={lead()}
        else={
          <Text maxFontSizeMultiplier={1.5} class="text-center text-base text-pretty text-muted-foreground">
            {note()}
          </Text>
        }
      >
        {(lead) => (
          <View
            role="button"
            accessibilityLabel={lead().text}
            onPress={() => lead().run()}
            class={`min-h-8 flex-row items-center gap-1 rounded-full pr-2 pl-3 transition-colors duration-120 hover:bg-hover active:bg-press ${focus}`}
          >
            <Text class="text-base font-medium text-primary">{lead().text}</Text>
            <Icon name="chevron-right" class="size-4 tint-primary" />
          </View>
        )}
      </If>
    </View>
  );
}
