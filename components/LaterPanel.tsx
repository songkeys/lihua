import { type Signal, signal } from "nsh";
import { t } from "nsh/i18n";
import { type Asking, choices } from "../src/later";
import { engine } from "../src/native";
import { clock, moment } from "../src/text";
import { type Choice, Chooser, Panel } from "../ui/Panel";
import type { IconName } from "../ui/icons";

/** Times whose names say which day they are on. */
const near = ["today", "evening", "tomorrow"];

const icons: Record<string, IconName> = {
  today: "clock",
  evening: "moon",
  tomorrow: "sunrise",
  weekend: "sofa",
  week: "calendar",
};

/** Asks for a time: one of the usual ones, or any that can be typed. */
export function LaterPanel(props: { asking: Signal<Asking | null> }) {
  const { asking } = props;
  const close = () => asking.set(null);
  return (
    <Panel open={asking() !== null} label={asking()?.title ?? ""} onClose={close} class="w-[400px]">
      <If when={asking()}>{(ask) => <Times ask={ask()} onClose={close} />}</If>
    </Panel>
  );
}

function Times(props: { ask: Asking; onClose: () => void }) {
  const text = signal("");
  // What was asked stays the same while the panel closes.
  const { done, someday, title, note } = props.ask;
  const typed = (): Choice[] => {
    try {
      const at = engine.when(text());
      return [{ id: "typed", label: moment(at), icon: "calendar-clock", run: () => done(at) }];
    } catch {
      return [];
    }
  };
  const usual = (): Choice[] => [
    ...choices().map(({ id, label, at }) => ({
      id,
      label,
      icon: icons[id],
      aside: near.includes(id) ? clock(at) : moment(at),
      run: () => done(at),
    })),
    ...(someday ? [{ id: "someday", label: t("time.someday"), icon: "infinity" as const, run: () => done(null) }] : []),
  ];
  const matching = () => {
    const wanted = text().trim().toLowerCase();
    if (!wanted) return usual();
    return [...typed(), ...usual().filter((choice) => choice.label.toLowerCase().includes(wanted))];
  };
  return (
    <Chooser
      label={title}
      title={title}
      note={note}
      placeholder={t("later.placeholder")}
      query={text()}
      onQuery={text.set}
      choices={matching()}
      empty={t("later.unknown")}
      onClose={props.onClose}
    />
  );
}
