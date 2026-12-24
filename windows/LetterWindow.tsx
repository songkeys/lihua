import { keymap, Scroll, signal, Text, View } from "nsh";
import { Input } from "nsh/base";
import { Window } from "nsh/desktop";
import { t } from "nsh/i18n";
import { keepSaved, LetterActions, Signature } from "../components/Composer";
import { LaterPanel } from "../components/LaterPanel";
import { LetterFiles } from "../components/LetterFiles";
import { Recipients } from "../components/Recipients";
import { Writing } from "../components/Writing";
import { attachDropped } from "../src/files";
import type { Asking } from "../src/later";
import { close, type Letter, letters, send } from "../src/letters";
import { accounts } from "../src/mail";
import { Select } from "../ui/Select";
import { Tip } from "../ui/Tip";
import { Toaster } from "../ui/Toast";

let opened = 0;

/** A window for every letter that is not a reply under its conversation. */
export function LetterWindows() {
  return (
    <Each of={letters()}>
      {(letter) => (
        <Window
          id={`letter ${++opened}`}
          title={letter().subject() || t("compose")}
          titleBar={{ style: "hidden", height: 44 }}
          defaultSize={{ width: 640, height: 560 }}
          minSize={{ width: 480, height: 360 }}
          onOpenChange={(e) => !e.open && letters().includes(letter()) && close(letter())}
        >
          <Paper letter={letter()} />
        </Window>
      )}
    </Each>
  );
}

function Paper(props: { letter: Letter }) {
  const { letter } = props;
  const asking = signal<Asking | null>(null);
  const copies = signal(letter.cc().length + letter.bcc().length > 0);
  const asked = !copies();
  keepSaved(letter);
  keymap.bind("mod+enter", () => send(letter), { when: "always", overFocused: true });
  keymap.bind("mod+shift+c", () => copies.set(true), { when: "always", overFocused: true });
  return (
    <View class="flex-1 bg-background" onFileDrop={(e) => void attachDropped(letter.files, e)}>
      <View class="h-11 shrink-0 flex-row items-center justify-end pr-2.5 pl-24" desktop={{ windowDrag: true }}>
        <If when={accounts().length > 1}>
          <Select
            quiet
            label={t("compose.from")}
            value={letter.accountId()}
            options={accounts().map((a) => ({ value: a.id, title: a.email, dot: `bg-account-${a.color + 1}` }))}
            onChange={letter.accountId.set}
          />
        </If>
      </View>
      <View class="shrink-0 px-6">
        <View class="flex-row items-start border-b border-border">
          <View class="flex-1">
            <Recipients letter={letter} field="to" label={t("compose.to")} autoFocus={letter.to().length === 0} />
          </View>
          <If when={!copies()}>
            {/* Tab goes from the people to the subject. */}
            <View
              class="group"
              role="button"
              focusable={false}
              accessibilityLabel={t("compose.copies")}
              tooltip={<Tip label={t("compose.copies.tip")} shortcut="mod+shift+c" />}
              onPress={() => copies.set(true)}
            >
              <Text class="text-sm/[40px] text-faint group-hover:text-foreground">{t("compose.copies")}</Text>
            </View>
          </If>
        </View>
        <If when={copies()}>
          <View class="border-b border-border">
            <Recipients letter={letter} field="cc" label={t("compose.cc")} autoFocus={asked} />
          </View>
          <View class="border-b border-border">
            <Recipients letter={letter} field="bcc" label={t("compose.bcc")} />
          </View>
        </If>
        <Input
          value={letter.subject()}
          onChange={(e) => letter.subject.set(e.value)}
          accessibilityLabel={t("compose.subject")}
          placeholder={t("compose.subject")}
          class="h-14 border-b border-border font-letter text-xl font-semibold text-foreground placeholder:text-faint"
        />
      </View>
      <Scroll class="flex-1" contentClass="min-h-full px-6 py-4">
        <Writing letter={letter} autoFocus={letter.to().length > 0} />
        <Signature of={letter.accountId()} />
        {/* The rest of the page is the letter's too. */}
        <View class="min-h-10 flex-1 cursor-text" focusable={false} onPress={() => letter.editor.focus()} />
      </Scroll>
      <View class="shrink-0 border-t border-border px-3">
        <LetterFiles files={letter.files} />
        <LetterActions letter={letter} asking={asking} />
      </View>
      <LaterPanel asking={asking} />
      <Toaster onlyBad class="inset-x-0 bottom-14 px-6" />
    </View>
  );
}
