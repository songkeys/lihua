import { signal } from "nsh";
import { t } from "nsh/i18n";
import { commands } from "../src/commands";
import { go, search, select } from "../src/mail";
import { engine } from "../src/native";
import { senders } from "../src/text";
import { paletteOpen } from "../src/windows";
import { type Choice, Chooser, Panel } from "../ui/Panel";

/** Everything the app can do and every letter in it, by typing. */
export function Palette() {
  const close = () => paletteOpen.set(false);
  return (
    <Panel open={paletteOpen()} label={t("palette")} onClose={close}>
      <If when={paletteOpen()}>
        <Commands onClose={close} />
      </If>
    </Panel>
  );
}

function Commands(props: { onClose: () => void }) {
  const text = signal("");
  // The commands are the ones there were when it opened.
  const all = commands();
  const found = (): Choice[] => {
    const wanted = text().trim().toLowerCase();
    if (!wanted) return all;
    const named = all.filter((command) =>
      [command.label, ...(command.keywords ?? [])].some((word) => word.toLowerCase().includes(wanted)),
    );
    const letters = engine.search(wanted, null, 6).map((thread): Choice => ({
      id: thread.id,
      label: senders(thread),
      hint: thread.subject,
      icon: "mail",
      group: t("palette.letters"),
      run: () => {
        go(thread.place);
        select(thread.id);
      },
    }));
    const everywhere: Choice = {
      id: "search",
      label: t("palette.search", { text: text().trim() }),
      icon: "search",
      group: t("palette.letters"),
      run: () => search(text().trim()),
    };
    return [...named, ...letters, everywhere];
  };
  return (
    <Chooser
      label={t("palette")}
      placeholder={t("palette.placeholder")}
      query={text()}
      onQuery={text.set}
      choices={found()}
      empty={t("palette.empty")}
      onClose={props.onClose}
    />
  );
}
