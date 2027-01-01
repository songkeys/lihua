import { effect, type InputRef, Text, untracked, View, type ViewRef } from "nsh";
import { Input } from "nsh/base";
import { t } from "nsh/i18n";
import { desk, TOP } from "../src/desk";
import { NAME } from "../src/folders";
import { bindSearch } from "../src/keys";
import { stand } from "../src/later";
import { compose, onDesk } from "../src/letters";
import {
  account,
  accountOf,
  clear,
  clears,
  endSearch,
  enter,
  find,
  inside,
  page,
  pageName,
  query,
  recalled,
  search,
  typing,
} from "../src/mail";
import { folderItems } from "../src/menus";
import { keyOf } from "../src/shortcuts";
import { IconButton } from "../ui/Button";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import { MenuButton } from "../ui/Menu";
import { Tip } from "../ui/Tip";
import { BLANK, shared } from "./Composer";
import { follow, unfold } from "./motion";
import { paper } from "./Paper";

/** How high what stands over the list is, and the room between. */
const TALL = 34;
const GAP = 6;

/** Over the list: which page this is, a way to look for letters, whose field takes the place of that, and paper to write on. */
export function ListHead() {
  const on = () => query() !== null;
  /** The one account that is shown, if that is not all there is. */
  const only = () => accountOf(account() ?? "");
  return (
    <View
      class="absolute z-20"
      style={{ left: desk().list.left, width: desk().list.width - 8, top: 0, height: TOP }}
      desktop={{ windowDrag: true }}
    >
      <View
        class={`absolute inset-y-0 left-5 flex-row items-center gap-2 transition-opacity duration-120 ${on() ? "opacity-0" : ""}`}
        style={{ right: 2 * (TALL + GAP) }}
        accessibilityElementsHidden={on()}
      >
        <If when={page() === "folder"} else={<Name of={page() === "activity" ? t("agents") : pageName()} />}>
          <Folder />
        </If>
        <If when={only()}>
          {(one) => (
            <View class="min-w-0 shrink flex-row items-center gap-1.5">
              <View class={`size-1.5 rounded-full bg-account-${one().color + 1}`} />
              <Text class="min-w-0 shrink truncate text-sm text-muted-foreground">{one().label}</Text>
            </View>
          )}
        </If>
        <If when={clears()}>
          <Clear />
        </If>
      </View>
      <Field on={on()} />
      <Blank />
    </View>
  );
}

const Name = (props: { of: string }) => (
  <Text role="header" class="min-w-0 shrink truncate text-lg font-semibold text-foreground">
    {props.of}
  </Text>
);

/** The name of a folder, with what can be done to that behind it. */
export function Folder() {
  let button!: ViewRef;
  effect(() => stand(NAME, button));
  return (
    <MenuButton items={folderItems} class="-mx-2 min-w-0 shrink">
      {(open) => (
        <View
          ref={button}
          role="button"
          accessibilityLabel={pageName()}
          class={`flex-row items-center gap-1 rounded-[9px] py-0.5 pr-1.5 pl-2 transition-colors duration-120 ${open() ? "bg-glass" : "hover:bg-glass-hover active:bg-glass"} ${focus}`}
        >
          <Name of={pageName()} />
          <Icon name="chevron-down" class="size-3.5" />
        </View>
      )}
    </MenuButton>
  );
}

/** Deletes for good all that lies on this page, which it asks about first. */
const Clear = () => (
  <View
    role="button"
    accessibilityLabel={t("clear…")}
    onPress={() => void clear()}
    class={`ml-auto min-h-7 shrink-0 flex-row items-center gap-1 rounded-full px-2.5 transition-colors duration-120 hover:bg-glass-hover active:bg-glass ${focus}`}
  >
    <Icon name="trash-2" class="size-3" />
    <Text class="text-small text-muted-foreground">{t("clear…")}</Text>
  </View>
);

/** A glass to look through, which grows into a field where what is looked for is written. What is found lies under it. */
function Field(props: { on: boolean }) {
  let field!: ViewRef;
  let input: InputRef | undefined;
  effect(() => {
    if (props.on) input?.focus();
    follow(field, unfold);
  });
  effect(() => {
    const { over } = recalled();
    input?.focus();
    if (over) input?.setSelection(0, untracked(query)?.length ?? 0);
  });
  const onKeyPress = bindSearch();
  return (
    <View
      ref={field}
      role={props.on ? undefined : "button"}
      accessible={!props.on}
      focusable={!props.on}
      accessibilityLabel={props.on ? undefined : t("search")}
      tooltip={props.on ? undefined : <Tip label={t("search")} shortcut={keyOf("search")} />}
      onPress={() => (props.on ? input?.focus() : find())}
      class={`absolute flex-row items-center gap-2.5 overflow-hidden rounded-full pr-1 pl-[9px] transition-colors duration-120 ${focus} ${props.on ? "bg-glass-press ring-1 ring-ring/70" : "hover:bg-glass-press active:bg-glass"}`}
      style={{
        top: (TOP - TALL) / 2,
        height: TALL,
        right: TALL + GAP,
        width: props.on ? desk().list.width - 8 - TALL - GAP : TALL,
      }}
    >
      <Icon name="search" class="size-4" />
      <If when={props.on}>
        <Input
          ref={input}
          autoFocus
          value={query() ?? ""}
          onChange={(e) => search(e.value)}
          onKeyPress={onKeyPress}
          // What was found takes the keys as it opens, and nothing else does.
          submitBehavior="submit"
          onSubmit={() => void enter()}
          onFocus={() => typing.set(true)}
          onBlur={() => typing.set(false)}
          accessibilityLabel={t(inside() ? "find" : "search")}
          placeholder={t(inside() ? "find" : "search.placeholder")}
          class="h-full min-w-0 flex-1 text-sm text-foreground caret-primary placeholder:text-muted-foreground"
        />
        <IconButton small icon="x" label={t("close")} shortcut="escape" onPress={endSearch} />
      </If>
    </View>
  );
}

/** Blue paper to write on. It opens into a page and is gone from here for as long as that lies on the desk. */
const Blank = () => (
  <View class="absolute right-0" style={{ top: (TOP - TALL) / 2, width: TALL, height: TALL }}>
    <If when={!onDesk()}>
      <View
        sharedElement={shared(BLANK)}
        sharedTransition={unfold}
        sharedResize="clip"
        role="button"
        accessibilityLabel={t("compose")}
        tooltip={<Tip label={t("compose")} shortcut={keyOf("compose")} />}
        onPress={() => compose()}
        class={`absolute inset-0 items-center justify-center rounded-[9px] shadow-sm ring-1 ring-blue-line ${focus} ${paper.blue}`}
      >
        <View sharedElement={shared(`${BLANK} word`)} sharedTransition={unfold}>
          <Icon name="square-pen" class="size-[17px] tint-blue-ink" />
        </View>
      </View>
    </If>
  </View>
);
