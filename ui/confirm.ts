import { AlertDialog } from "nsh/base";
import { t } from "nsh/i18n";

/** Asks before something that cannot be taken back. `yes` says what it is. */
export async function confirm(title: string, description: string, yes: string) {
  const { action } = await AlertDialog.show({
    title,
    description,
    actions: [
      { label: t("cancel"), role: "cancel", id: "no" },
      { label: yes, role: "destructive", id: "yes" },
    ],
  });
  return action === "yes";
}
