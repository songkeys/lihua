import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { Command, type CommandItem, Dialog } from "nsh/base";
import { Icon } from "./Icon";
import type { IconName } from "./icons";
import { Key } from "./Key";

/** One line of a panel: a command, a time, a letter. */
export type Choice = Omit<CommandItem, "label"> & {
  label: string;
  icon?: IconName;
  /** What more there is to say, after the label. */
  hint?: string;
  /** What it comes to, at the end of the line. */
  aside?: string;
  run: () => void;
};

/** A panel that floats over the window, for one thing at a time. */
export function Panel(props: {
  open: boolean;
  label: string;
  onClose: () => void;
  class?: string;
  children: JSX.Element;
}) {
  return (
    <Dialog
      open={props.open}
      animation="fade"
      accessibilityLabel={props.label}
      onOpenChange={(e) => !e.open && props.onClose()}
      backdropClass="bg-scrim"
      class={`mt-[92px] w-[560px] self-center overflow-hidden rounded-[16px] bg-popover-solid shadow-2xl ring-1 ring-border ${props.class ?? ""}`}
    >
      {props.children}
    </Dialog>
  );
}

/** A field over the choices it narrows. */
export function Chooser(props: {
  label: string;
  placeholder: string;
  query: string;
  onQuery: (query: string) => void;
  choices: Choice[];
  empty: string;
  title?: string;
  /** What to know before choosing. */
  note?: string;
  onClose: () => void;
}) {
  const find = (id: string) => props.choices.find((choice) => choice.id === id);
  return (
    <Command
      items={props.choices}
      filterable={false}
      query={props.query}
      onQueryChange={(e) => props.onQuery(e.query)}
      placeholder={props.placeholder}
      accessibilityLabel={props.label}
      autoFocus
      onCancel={props.onClose}
      onSelect={({ id }) => {
        const choice = find(id);
        props.onClose();
        choice?.run();
      }}
      header={
        <If when={props.title}>
          <Text class="px-[18px] pt-3.5 text-xs font-medium text-faint">{props.title}</Text>
        </If>
      }
      footer={
        <If when={props.note}>
          <Text class="border-t border-border px-[18px] py-2.5 text-xs text-faint">{props.note}</Text>
        </If>
      }
      searchBarClass="border-b border-border px-[18px]"
      searchClass={`${props.title ? "h-10" : "h-[52px]"} text-[16px] text-foreground placeholder:text-faint`}
      // With its headings, that ends between two rows.
      listClass="max-h-[368px] p-2"
      groupClass="px-2.5 pt-2.5 pb-1 text-xs font-medium text-faint"
      separatorClass="h-1"
      itemClass="h-9 rounded-[9px] px-2.5 focus:bg-selected active:bg-press disabled:opacity-40"
      empty={<Text class="py-8 text-center text-sm text-faint">{props.empty}</Text>}
      renderItem={(entry) => {
        const choice = find(entry.id);
        return (
          <View class="flex-1 flex-row items-center gap-3">
            <If when={choice?.icon}>
              <Icon name={choice!.icon!} />
            </If>
            <Text class="min-w-0 shrink truncate text-sm text-foreground">{entry.label}</Text>
            <Text class="min-w-0 flex-1 truncate text-sm text-faint">{choice?.hint ?? ""}</Text>
            <If when={choice?.aside}>
              <Text class="text-sm text-faint">{choice!.aside!}</Text>
            </If>
            <If when={entry.checked}>
              <Icon name="check" class="tint-primary" />
            </If>
            <If when={entry.shortcut}>
              <Key shortcut={entry.shortcut!} />
            </If>
          </View>
        );
      }}
    />
  );
}
