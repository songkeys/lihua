import { computed, safeArea, Scroll, View } from "nsh";
import { Sheet } from "nsh/base";
import { t } from "nsh/i18n";
import { Daylight } from "../components/Daylight";
import { Behind, lying, paper } from "../components/Paper";
import { Postmark } from "../components/Postmark";
import { Flying } from "../components/Reader";
import { SignIn } from "../components/SignIn";
import { GREETING, greeted, Letter, look } from "../components/Welcome";
import { desk, EDGE, sides } from "../src/desk";
import { greeting, mailbox } from "../src/mail";
import { putAway, SHEET, sheet, signIn, type SignInForm, signingIn } from "../src/signin";
import { Button } from "../ui/Button";

/** What there is before there is any mail: a letter from the one it is named after, and the two ways to begin. */
export function Hello() {
  const waits = () => !mailbox();
  const button = () => `min-h-[50px] ${low() ? "flex-1" : ""}`;
  /** On a phone that lies on its side the two buttons share a line, for more of the letter to be seen. */
  const low = () => desk().height < 480;
  const wide = () => Math.min(desk().list.width - 32, low() ? 560 : 420);
  const middle = () => ({ x: desk().middle, y: desk().height / 2 });
  return (
    <View class={`absolute inset-0 ${waits() ? "" : "pointer-events-none"}`} accessibilityElementsHidden={!waits()}>
      <If when={waits()}>
        <Daylight at={{ x: desk().width / 2, y: desk().height * 0.3 }} clear={false}>
          {null}
        </Daylight>
      </If>
      <Flying id={GREETING} at={middle()}>
        <Scroll
          class="absolute inset-0"
          contentStyle={{
            paddingTop: desk().top,
            paddingBottom: Math.max(safeArea().bottom, 16) + (low() ? HIGH : 2 * HIGH + 10) + 18,
            ...sides(),
          }}
          contentClass="min-h-full justify-center"
        >
          <View
            class={`rounded-[8px] pt-8 pb-7 transition-opacity duration-240 ${paper.white} ${waits() || greeting() || greeted() ? "" : "opacity-0"}`}
            style={{ marginHorizontal: EDGE, paddingHorizontal: desk().letter.margin, boxShadow: lying() }}
          >
            <Letter />
            <If when={greeted()}>
              <Postmark at={Date.now()} fresh class="absolute top-7 right-[74px] w-[74px]" />
            </If>
          </View>
        </Scroll>
      </Flying>
      <View
        class={`absolute gap-2.5 transition-opacity duration-160 ${low() ? "flex-row" : ""} ${waits() ? "" : "opacity-0"}`}
        style={{ left: desk().middle - wide() / 2, width: wide(), bottom: Math.max(safeArea().bottom, 16) }}
      >
        <Button large kind="primary" class={button()} label={t("account.add…")} onPress={() => signIn()} />
        <Button large kind="glass" class={button()} label={t("letter.look")} onPress={look} />
      </View>
    </View>
  );
}

/** How high the two buttons at the foot are. */
const HIGH = 50;

/** The blue sheet that a mailbox is added on. It comes up from below, and pulled down it is put away as it is. */
export function SignInSheet() {
  const last = computed<SignInForm | null>((before = null) => sheet() ?? before);
  /** Once it is stamped it leaves by itself. */
  const end = () => signingIn() && !signingIn()!.stamped() && putAway();
  return (
    <Sheet
      open={sheet() !== null}
      onOpenChange={(e) => void (!e.open && end())}
      closeOnSwipe
      // Android's button goes back one step.
      closeOnEscape={false}
      onCancel={() => signingIn()?.back()}
      detents={["large"]}
      backdropClass="bg-scrim"
      accessibilityLabel={t("signin.title")}
    >
      <Flying id={SHEET} at={{ x: desk().middle, y: desk().height / 2 }}>
        <View
          class={`flex-1 rounded-t-[22px] pb-[env(safe-area-inset-bottom)] shadow-2xl ${paper.blue}`}
          style={sides()}
        >
          <Each of={last() ? [last()!] : []}>{(form) => <SignIn form={form()} />}</Each>
          <If when={!last()?.stamped()}>
            <Behind class="bg-linear-to-r from-blue to-blue-low" />
          </If>
        </View>
      </Flying>
    </Sheet>
  );
}
