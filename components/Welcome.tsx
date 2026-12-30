import { computed, createAnimatedValue, effect, Image, signal, Text, View, type ViewRef } from "nsh";
import { t } from "nsh/i18n";
import lihua from "../assets/lihua.svg";
import { desk, doorstep } from "../src/desk";
import { fly, greeting, leaving, lookAround, mailbox } from "../src/mail";
import { answer, SHEET, signIn, type SignInForm } from "../src/signin";
import { chinese, fullDay } from "../src/text";
import { Button } from "../ui/Button";
import { Cat } from "./Cat";
import { bring, follow, slide } from "./motion";
import { Blue, lying, paper, serif } from "./Paper";
import { Postmark } from "./Postmark";
import { Flying } from "./Reader";
import { SignIn } from "./SignIn";
import { Stamp } from "./Stamp";

/** The letter below, as it leaves the desk. */
export const GREETING = "greeting";
/** Whether it is dealt with, on its way to the others that are. */
export const greeted = () => leaving().some(({ id }) => id === GREETING);

/** What there is before there is any mail: a letter from the one it is named after, and a sheet to answer it on. */
export function Welcome() {
  const out = () => answer() !== null;
  /** What was written on that sheet last. It is still there when the sheet lies under the letter again. */
  const reply = computed<SignInForm | null>((last = null) => answer() ?? last);
  /** Whether both lie there for the user to begin. */
  const waits = () => !out() && !mailbox();
  const left = () => (out() ? doorstep().pair : doorstep().alone);
  const letter = () => doorstep().letter;
  const margin = () => doorstep().margin;
  const tall = () => doorstep().tall;
  /** How high the letter is and how wide the two buttons are, and where they lie then. */
  const high = signal(0);
  const wide = signal(0);
  const top = () => (doorstep().height - high() - BUTTONS) / 2;
  let column: ViewRef | undefined;
  let white: ViewRef | undefined;
  let blue: ViewRef | undefined;
  let words: ViewRef | undefined;
  effect(() => {
    out();
    for (const view of [column, white, blue, words]) follow(view);
  });
  // It is answered now: the sheet goes to the mail that comes, and the letter is taken away.
  const taken = createAnimatedValue(0);
  effect(() => void (mailbox() && !greeting() && !greeted() && bring(taken, 1, slide)));

  let begin!: ViewRef;
  let before = false;
  effect(() => {
    if (before && waits()) requestAnimationFrame(() => begin.focus());
    before = out();
  });

  /** The cat lies as far to the right as the paper hides it, and is as large as the buttons leave room for its tail. */
  const cat = () => {
    const right = doorstep().alone + letter() + EDGE;
    // There is no letter yet when the window opens, and no room beside it either.
    const room = Math.max(0, right - doorstep().alone - margin() - wide() - 20);
    const size = Math.min(desk().fold * 1.4, room / (CAT.right + CAT.tail));
    return { size, at: { x: right - CAT.right * size, y: top() + high() - CAT.down * size } };
  };
  return (
    <View
      class={`absolute inset-0 ${mailbox() ? "pointer-events-none" : ""}`}
      desktop={mailbox() ? undefined : { windowDrag: true }}
    >
      <Cat at={cat().at} size={cat().size} seen={waits() && high() > 0 && cat().size > 260} whole={false} />
      <Flying id={GREETING} at={{ x: doorstep().alone + letter() / 2, y: doorstep().height / 2 }}>
        <Flying id={SHEET} at={{ x: doorstep().pair + letter() + doorstep().blue / 2, y: doorstep().height / 2 }}>
          <View
            ref={(view: ViewRef) => (blue = view)}
            class={`absolute ${high() ? "" : "opacity-0"}`}
            style={{
              width: doorstep().blue + UNDER,
              left: left() + letter() - (out() ? UNDER : doorstep().blue + UNDER - EDGE),
              top: out() ? doorstep().top : top() + 14,
              height: out() ? tall() : Math.max(0, high() - 20),
            }}
          >
            <Blue out={out()}>
              {/* It opens with the sheet, so that no word is beside the paper meanwhile. */}
              <View
                ref={(view: ViewRef) => (words = view)}
                class={`absolute inset-0 overflow-hidden ${out() ? "" : "pointer-events-none"}`}
                disabled={!out()}
                accessibilityElementsHidden={!out()}
              >
                <Each of={reply() ? [reply()!] : []}>
                  {(form) => (
                    <View class="absolute top-0 right-0" style={{ left: UNDER, height: tall() }}>
                      <SignIn form={form()} />
                    </View>
                  )}
                </Each>
              </View>
            </Blue>
          </View>
        </Flying>
        <View
          ref={(view: ViewRef) => (column = view)}
          class="pointer-events-box-none absolute inset-y-0 justify-center"
          style={{
            left: left(),
            width: letter(),
            transform: [{ translateY: taken.interpolate({ inputRange: [0, 1], outputRange: [0, doorstep().height] }) }],
          }}
        >
          <View
            ref={(view: ViewRef) => (white = view)}
            onLayout={(e) => high.set(e.bounds.size.height)}
            class={`rounded-[8px] ${doorstep().low ? "pt-8 pb-7" : "pt-11 pb-10"} ${paper.white}`}
            style={{ paddingLeft: margin(), paddingRight: margin(), boxShadow: lying() }}
          >
            <Letter />
            <If when={greeted()}>
              <Postmark
                at={Date.now()}
                fresh
                class={`absolute ${doorstep().low ? "top-7 right-[74px] w-[74px]" : "top-10 right-[96px] w-[92px]"}`}
              />
            </If>
          </View>
          <View
            class={`flex-row items-end gap-3 self-start transition-opacity ${waits() ? "delay-120 duration-200" : "pointer-events-none opacity-0 duration-80"}`}
            style={{ height: BUTTONS, marginLeft: margin(), marginBottom: out() ? -BUTTONS : 0 }}
            disabled={!waits()}
            accessibilityElementsHidden={!waits()}
            onLayout={(e) => wide.set(e.bounds.size.width)}
          >
            <Button
              ref={(view) => (begin = view)}
              large
              kind="primary"
              label={t("account.add…")}
              onPress={() => signIn()}
            />
            <Button large kind="glass" label={t("letter.look")} onPress={look} />
          </View>
        </View>
      </Flying>
    </View>
  );
}

/** The letter is read, so it goes to the others that are dealt with, and the sample is what lies under it. */
export function look() {
  lookAround();
  // How many letters there are is not told anew while one flies, so it has to be known by then.
  requestAnimationFrame(() => fly({ id: GREETING, to: "done" }));
}

/** The room under the letter that the two buttons take. */
const BUTTONS = 72;
/** How much of the blue sheet looks out from under the letter, and how much stays there once it is out. */
const EDGE = 30;
const UNDER = 14;
/** How far the cat reaches from the middle of its body, in parts of its size, and how far down its tail comes out. */
const CAT = { right: 0.37, tail: 0.04, down: 0.39 };

/** What the letter says. Where there is less room it is set smaller, so that all of it is in view. */
export function Letter() {
  const low = () => doorstep().low;
  const Words = (props: { class?: string; children: string }) => (
    <Text
      maxFontSizeMultiplier={doorstep().most}
      class={`text-pretty ${serif} text-foreground ${low() ? "text-base" : "text-lg"} ${props.class ?? ""}`}
    >
      {props.children}
    </Text>
  );
  const gap = () => (low() ? "mt-2.5" : "mt-3");
  return (
    <>
      <Stamp
        of="desk@lihua.example"
        name={t("letter.signature")}
        class={`absolute rotate-3 ${low() ? "top-5 right-6 w-[68px]" : "top-6 right-8 w-[84px]"}`}
      />
      <Words class={`${low() ? "pr-14" : "pr-20"} text-2xl font-semibold tracking-[-0.01em]`}>
        {t("letter.subject")}
      </Words>
      <Words class={low() ? "mt-3" : "mt-4"}>{t("letter.greeting")}</Words>
      <Each of={t("letter.text").split("\n\n")}>{(paragraph) => <Words class={gap()}>{paragraph()}</Words>}</Each>
      <Words class={gap()}>{t("letter.closing")}</Words>
      {/* A Chinese letter is signed at its right, with the day under the name. */}
      <View class={chinese() ? "mt-3 items-end gap-1" : "mt-1 flex-row items-end justify-between"}>
        <View class="flex-row items-center gap-2">
          <Image src={lihua} class="size-7" accessibilityElementsHidden />
          <Words class="text-2xl text-primary">{t("letter.signature")}</Words>
        </View>
        <Words class="text-base text-muted-foreground">{fullDay(Date.now())}</Words>
      </View>
    </>
  );
}
