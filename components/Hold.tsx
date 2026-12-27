import { View } from "nsh";
import { Dialog } from "nsh/base";
import { t } from "nsh/i18n";
import { closing } from "../src/mail";

/** Lies unseen over all there is in a window while nothing can be done with the mailbox. The window can still be moved. */
export const Hold = () => (
  <Dialog
    open={closing()}
    animation="none"
    closeOnEscape={false}
    accessibilityLabel={t("said.wait")}
    class="absolute inset-0"
  >
    <View testID="hold" class="flex-1" desktop={{ windowDrag: true }} />
  </Dialog>
);
