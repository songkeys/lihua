// The user's word on what agents want to send.
import { t } from "nsh/i18n";
import { toast } from "../ui/Toast";
import { attempt } from "./mail";
import { type Draft, engine } from "./native";

export function decline(draft: Draft, feedback = "") {
  if (attempt(() => engine.decline(draft.id, feedback))) toast(t("said.declined", { agent: draft.agent ?? "" }));
}
