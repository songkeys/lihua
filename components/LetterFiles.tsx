import { effect, Image, signal, Text, untracked, View, type ViewRef } from "nsh";
import { t } from "nsh/i18n";
import { pathToFileURL } from "url";
import { openFile } from "../src/files";
import { along, type Letter, place, taking } from "../src/letters";
import { glide } from "../src/mail";
import { type DraftFile, engine } from "../src/native";
import { isPicture, look, placeOf } from "../src/pictures";
import { fileLabel, size } from "../src/text";
import { FLOAT, windowHere } from "../src/windows";
import { IconButton } from "../ui/Button";
import { focus } from "../ui/focus";
import { Icon } from "../ui/Icon";

/** What most mailboxes take in one letter. */
const MOST = 25_000_000;

const scraps = "flex-row flex-wrap items-center gap-2 pb-3";
const scrap = "min-h-8 flex-row items-center gap-2 rounded-[8px] bg-blue-line pl-2.5";

/** A picture is shown by itself: the name that a camera gave it says nothing. */
function Sign(props: { of: DraftFile }) {
  const file = untracked(() => props.of);
  const picture = signal<string | null>(null);
  if (isPicture(file))
    void engine.file(file.id).then(
      (path) => picture.set(pathToFileURL(path).href),
      () => {},
    );
  return (
    <If when={picture()} else={<Icon name="paperclip" class="size-3.5 tint-blue-ink" />}>
      {(from) => <Image src={from()} class="-ml-1.5 size-6 rounded-[5px] object-cover" />}
    </If>
  );
}

const Name = (props: { of: DraftFile }) => (
  <>
    <Sign of={props.of} />
    <Text class="max-w-52 truncate text-sm text-blue-ink">{props.of.name}</Text>
    <If when={props.of.size}>{(bytes) => <Text class="text-xs text-blue-ink/85">{size(bytes())}</Text>}</If>
  </>
);

/** The files that leave with a letter beside its text, while it is written. */
export function LetterFiles(props: { letter: Letter; class?: string }) {
  const { letter } = props;
  const { files, coming, editor } = letter;
  const all = () => taking(letter).reduce((sum, file) => sum + (file.size ?? 0), 0);
  // Most are there before one could read that they are coming.
  const waits = signal(false);
  effect(() => {
    if (!coming()) return;
    const timer = setTimeout(() => waits.set(true), 300);
    return () => {
      clearTimeout(timer);
      waits.set(false);
    };
  });
  return (
    <If when={along(letter).length || waits() || all() > MOST}>
      <View class={`${scraps} ${props.class ?? ""}`}>
        <Each of={along(letter)} key={(file) => file.id}>
          {(file) => (
            <View class={`${scrap} pr-0.5`}>
              <Name of={file()} />
              <If when={file().picture}>
                <IconButton
                  blue
                  small
                  icon="image-up"
                  label={t("file.place", { name: file().name })}
                  onPress={() => {
                    glide();
                    place(letter, [file()]);
                    editor.focus();
                  }}
                />
              </If>
              <IconButton
                blue
                small
                icon="x"
                label={t("file.remove", { name: file().name })}
                onPress={() => {
                  glide();
                  files.set(files().filter(({ id }) => id !== file().id));
                }}
              />
            </View>
          )}
        </Each>
        <If when={waits()}>
          <View class={`${scrap} pr-3`}>
            <Icon name="paperclip" class="size-3.5 tint-blue-ink" />
            <Text class="text-sm text-blue-ink/85">{t("file.coming")}</Text>
          </View>
        </If>
        <If when={all() > MOST}>
          <Text role="alert" class="w-full text-sm text-blue-ink">
            {t("file.large", { size: size(all()) })}
          </Text>
        </If>
      </View>
    </If>
  );
}

function Scrap(props: { file: DraftFile }) {
  let view!: ViewRef;
  const window = windowHere();
  const open = () => {
    const { file } = props;
    // There it is too small for a picture, which its own app shows then.
    if (isPicture(file) && window !== FLOAT)
      look({ all: [{ from: file, about: file.name, place: () => placeOf(view) }], at: 0, window });
    else void openFile(file);
  };
  return (
    <View
      ref={(it) => (view = it)}
      role="button"
      accessibilityLabel={fileLabel(props.file)}
      onPress={open}
      class={`${scrap} pr-2.5 active:opacity-70 ${focus}`}
    >
      <Name of={props.file} />
    </View>
  );
}

/** The same once it is written: to be opened, not taken out. */
export const DraftFiles = (props: { files: DraftFile[] }) => (
  <If when={props.files.length}>
    <View class={scraps}>
      <Each of={props.files} key={(file) => file.id}>
        {(file) => <Scrap file={file()} />}
      </Each>
    </View>
  </If>
);
