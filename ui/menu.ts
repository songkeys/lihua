import type { ViewRef } from "nsh";
import { Menu, type MenuItem } from "nsh/desktop";

/** Opens a menu that hangs from a control, wherever the pointer is. */
export async function hang(control: ViewRef, items: MenuItem[]) {
  const place = await control.measure();
  if (!place) return;
  const { pagePosition, bounds } = place;
  await Menu.popup(items, { x: pagePosition.x + 6, y: pagePosition.y + bounds.size.height + 4 });
}
