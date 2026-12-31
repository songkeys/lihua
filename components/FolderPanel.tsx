import { signal, Text, View } from "nsh";
import { Command } from "nsh/base";
import { t } from "nsh/i18n";
import { having, make, question, type Question, rename } from "../src/folders";
import { foldersFor, inView, toFolder } from "../src/mail";
import type { Thread } from "../src/native";
import { Button } from "../ui/Button";
import { Field } from "../ui/Form";
import { Icon } from "../ui/Icon";
import { changeOver, lit, Panel, panelField, panelRow, Title } from "../ui/Panel";
import { Select } from "../ui/Select";
import { rowText, touch } from "../ui/touch";

/** Asks into which folder letters go, or what a folder is called, next to what it is about. */
export const FolderPanel = () => (
  <Panel asked={question} width={340}>
    {(ask, close) => (ask.what === "file" ? <Folders of={ask} onClose={close} /> : <Name of={ask} onClose={close} />)}
  </Panel>
);

/** Has the panel ask something else about the same letters. */
function askInstead(ask: Question) {
  changeOver();
  question.set(ask);
}

type Of<What> = Extract<Question, { what: What }>;

const ROW = touch ? 48 : 38;
const same = (one: string, other: string) => one.toLowerCase() === other.toLowerCase();
const within = (them: Thread[], name: string) => them.every(({ folders }) => folders.includes(name));

/** The folders there are, and one more: whatever name is typed that none of them has. */
function Folders(props: { of: Of<"file">; onClose: () => void }) {
  const { them, window, by, side } = props.of;
  const names = foldersFor(them);
  const text = signal("");
  const typed = () => text().trim();
  const rows = () => {
    const at = (name: string) => name.toLowerCase().indexOf(typed().toLowerCase());
    // Those that begin like that come first.
    const found = names.filter((name) => at(name) >= 0).sort((a, b) => Number(at(a) > 0) - Number(at(b) > 0));
    const other = typed() ? t("folder.make", { name: typed() }) : t("folder.new…");
    return [
      ...found.map((name) => ({ id: `in ${name}`, label: name })),
      ...(names.some((name) => same(name, typed())) ? [] : [{ id: `new ${typed()}`, label: other }]),
    ];
  };
  const choose = (id: string) => {
    const [, how, name] = /^(in|new) (.*)$/.exec(id)!;
    if (!name) return askInstead({ what: "make", them, window, by, side });
    props.onClose();
    toFolder(name, them, how === "new");
  };
  return (
    <View>
      <Title onClose={props.onClose}>{t("folder.title")}</Title>
      <Command
        items={rows()}
        filterable={false}
        query={text()}
        onQueryChange={({ query }) => text.set(query)}
        placeholder={t("folder.placeholder")}
        accessibilityLabel={t("folder.title")}
        autoFocus={!touch}
        onCancel={props.onClose}
        onSelect={({ id }) => choose(id)}
        {...panelField("mx-3 mt-1 mb-2")}
        listClass="px-2 pb-2"
        // Room for all of them, so that nothing moves while one is looked for, and a part of the next where there are more.
        listStyle={{ height: Math.min(names.length + 1, 8.5) * ROW + 8 }}
        itemClass={`${panelRow} ${lit}`}
        renderItem={({ id, label }) => {
          const there = id.startsWith("in ");
          return (
            <View class="flex-row items-center gap-3" style={{ minHeight: ROW }}>
              <Icon name={there ? "folder" : "folder-plus"} />
              <Text class={`min-w-0 shrink grow truncate ${rowText} text-foreground`}>{label}</Text>
              <If when={there && within(them, label)}>
                <Icon name="check" class="tint-primary" />
              </If>
            </View>
          );
        }}
      />
    </View>
  );
}

/** Asks for a name: of a new folder, or for one that is there. */
function Name(props: { of: Of<"make"> | Of<"rename">; onClose: () => void }) {
  const { of } = props;
  const old = of.what === "rename" ? of.folder : "";
  const them = of.what === "make" ? of.them : undefined;
  const name = signal(old);
  const typed = () => name().trim();
  const where = signal(inView()[0].id);
  const taken = () =>
    old && having(old).some(({ folders }) => folders.some((one) => same(one, typed()) && !same(one, old)));
  const ready = () => typed() !== "" && typed() !== old && !taken();
  const done = () => {
    if (!ready()) return;
    props.onClose();
    if (old) rename(old, typed());
    else if (them) toFolder(typed(), them, true);
    else make(where(), typed());
  };
  return (
    <View>
      <Title onClose={props.onClose}>{t(old ? "folder.rename" : "folder.new")}</Title>
      <View class="gap-3 px-3 pt-1 pb-3">
        <Field
          autoFocus
          selected
          label={t("folder.name")}
          placeholder={t("folder.name")}
          value={name()}
          onChange={name.set}
          onSubmit={done}
          class={touch ? "rounded-[18px]" : "min-h-9 rounded-[12px]"}
        />
        <View class="flex-row items-center justify-between gap-3">
          <View class="min-w-0 shrink">
            <If when={them}>
              {(them) => (
                <Button
                  kind="quiet"
                  label={t("back")}
                  onPress={() => askInstead({ ...of, what: "file", them: them() })}
                  class="-ml-2"
                />
              )}
            </If>
            <If when={!old && !them && inView().length > 1}>
              <Select
                label={t("folder.account")}
                value={where()}
                options={inView().map(({ id, label, color }) => ({
                  value: id,
                  title: label,
                  dot: `bg-account-${color + 1}`,
                }))}
                onChange={where.set}
              />
            </If>
            <If when={taken()}>
              <Text role="alert" class="pl-2 text-sm text-muted-foreground">
                {t("folder.taken")}
              </Text>
            </If>
          </View>
          <Button
            kind="primary"
            label={t(old ? "folder.rename.yes" : "folder.create")}
            disabled={!ready()}
            onPress={done}
          />
        </View>
      </View>
    </View>
  );
}
