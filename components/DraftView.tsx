import { effect, type JSX, Text, View, type ViewRef } from "nsh";
import { TextView } from "nsh/base";
import { t } from "nsh/i18n";
import { discardDraft, edit, post, sendNow, sending, stuck } from "../src/letters";
import { accountOf, sought } from "../src/mail";
import type { Draft } from "../src/native";
import { explain, moment, nameOf, spaced } from "../src/text";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { Signature } from "./Composer";
import { DraftFiles } from "./LetterFiles";
import { lettering } from "./MessageView";
import { Stamp } from "./Stamp";

/** Brings a draft into view when it is what the user looks for. */
export const seek = (id: () => string, place: () => ViewRef) =>
  effect(() => {
    if (sought() === id()) place().reveal({ vertical: "nearest" });
  });

/** A letter the user wrote that is not there yet, set like the ones that are: how it stands, and what can be done about it. */
export function DraftView(props: { draft: Draft; first?: boolean }) {
  const draft = () => props.draft;
  const account = () => accountOf(draft().accountId);
  const everyone = () => [...draft().to, ...draft().cc, ...draft().bcc];
  let place!: ViewRef;
  seek(
    () => draft().id,
    () => place,
  );
  const under = () => {
    const { state, error } = draft();
    if (state === "unsure") return `${error ? explain(error) : ""} ${t("draft.unsure.note")}`;
    return state === "failed" && error ? explain(error) : "";
  };
  return (
    // With some room under it, or the edge of the page would fade its buttons when it is revealed.
    <View ref={place} class={`pb-7 ${props.first ? "" : "border-t border-border"}`}>
      <View class="flex-row items-center gap-3 py-4">
        <Stamp name={account()?.name || account()?.email || ""} address={account()?.email ?? ""} />
        <View class="min-w-0 flex-1">
          <Text class="text-sm font-semibold text-foreground">{t("me")}</Text>
          <Text class="truncate text-xs text-faint">
            {everyone().length ? spaced(t("to", { names: everyone().map(nameOf).join(", ") })) : t("draft.nobody")}
          </Text>
        </View>
        <Standing draft={draft()} />
      </View>
      <View class={`gap-4 transition-opacity duration-240 ${sending(draft()) ? "opacity-60" : ""}`}>
        <TextView
          markdown={draft().body}
          options={{ preserveLineBreaks: true, html: false, math: false }}
          classes={lettering}
          selectable
        />
        <Signature of={draft().accountId} />
        <DraftFiles files={draft().files} />
      </View>
      <If when={under()}>
        <Text class="select-text mt-5 text-sm text-destructive">{under()}</Text>
      </If>
      <If when={!sending(draft())}>
        <View class="mt-4 flex-row items-center gap-2">
          <If when={stuck(draft())}>
            <Button kind="primary" icon="arrow-up" label={t("draft.again")} onPress={() => post(draft().id)} />
          </If>
          <If when={draft().state === "queued"}>
            <Button icon="arrow-up" label={t("draft.now")} onPress={() => sendNow(draft())} />
          </If>
          <If when={draft().state !== "unsure"}>
            <Button label={t("draft.edit")} onPress={() => edit(draft())} />
          </If>
          <View class="flex-1" />
          <Button kind="quiet" label={t("compose.discard")} onPress={() => discardDraft(draft())} />
        </View>
      </If>
    </View>
  );
}

/** How a draft stands, where a letter has its date. */
function Standing(props: { draft: Draft }) {
  const draft = () => props.draft;
  const said = (): JSX.Element => {
    if (sending(draft())) return <Text class="text-xs text-faint">{t("said.sending")}</Text>;
    if (stuck(draft()))
      return (
        <>
          <Icon name="circle-alert" class="size-3.5 tint-destructive" />
          <Text class="text-xs font-medium text-destructive">{t(`draft.${draft().state as "failed" | "unsure"}`)}</Text>
        </>
      );
    if (draft().state === "queued")
      return (
        <>
          <Icon name="clock" class="size-3.5 tint-faint" />
          <Text class="text-xs text-faint">
            {draft().error ? t("draft.offline") : t("said.scheduled", { time: moment(draft().sendAt!, true) })}
          </Text>
        </>
      );
    return <Text class="text-xs text-faint">{moment(draft().updatedAt)}</Text>;
  };
  return <View class="flex-row items-center gap-1.5">{said()}</View>;
}
