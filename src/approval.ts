// The user's word on what agents want to send.
import { t } from "nsh/i18n";
import { toast } from "../ui/Toast";
import { attempt, glide } from "./mail";
import { type Draft, engine } from "./native";

/** Sends a draft back to the agent that wrote it, which reads what the user said. */
export function decline(draft: Draft, feedback: string) {
  glide();
  if (attempt(() => engine.decline(draft.id, feedback))) toast(t("said.declined", { agent: draft.agent ?? "" }));
}
