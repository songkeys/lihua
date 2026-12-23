import { Image, Text, View } from "nsh";
import { t } from "nsh/i18n";
import lihua from "../assets/lihua.svg";
import paper from "../assets/stamp.svg";
import { lookAround } from "../src/mail";
import { fullDay } from "../src/text";
import { signingIn } from "../src/windows";
import { Button } from "../ui/Button";
import { Postmark } from "./Postmark";

/** What there is before there is any mail: a letter from the one it is named after. */
export function Welcome() {
  return (
    <View class="flex-1 items-center justify-center bg-glass" desktop={{ windowDrag: true }}>
      <View class="w-[560px] rounded-[6px] bg-background px-14 pt-12 pb-12 shadow-2xl ring-1 ring-border">
        <View class="absolute top-9 right-10">
          <BrandStamp />
          <Postmark
            at={Date.now()}
            label={String(new Date().getFullYear())}
            ink="primary"
            class="absolute top-8 -left-9 opacity-45"
          />
        </View>
        <Text class="font-letter text-[17px]/[30px] text-foreground">{t("letter.greeting")}</Text>
        <Text class="mt-3 pr-24 font-letter text-[17px]/[30px] text-foreground">{t("letter.first")}</Text>
        <Text class="mt-3 font-letter text-[17px]/[30px] text-foreground">{t("letter.second")}</Text>
        <Text class="mt-3 font-letter text-[17px]/[30px] text-foreground">{t("letter.closing")}</Text>
        <View class="mt-4 items-end">
          <Text class="font-letter text-[22px]/[32px] text-primary">{t("letter.signature")}</Text>
          <Text class="font-letter text-[15px]/[24px] text-muted-foreground">{fullDay(Date.now())}</Text>
        </View>
      </View>
      <View class="mt-8 flex-row gap-2.5">
        <Button kind="primary" label={t("account.add…")} onPress={() => signingIn.set({ account: null })} />
        <Button label={t("letter.look")} onPress={lookAround} />
      </View>
      <Text class="mt-4 text-xs text-muted-foreground">{t("letter.note")}</Text>
    </View>
  );
}

function BrandStamp() {
  return (
    <View class="h-[90px] w-[72px]" accessibilityElementsHidden>
      <Image src={paper} class="absolute inset-0 opacity-20 tint-primary" />
      <View class="absolute inset-[7px] items-center justify-center rounded-[2px] border border-primary/25 bg-primary/10">
        <Image src={lihua} class="h-[42px] w-[43px]" />
      </View>
    </View>
  );
}
