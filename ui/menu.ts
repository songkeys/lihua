import type { ViewRef } from "nsh";
import { Menu, type MenuItem } from "nsh/desktop";

/** Opens a menu that hangs from a control or stands `beside` it, wherever the pointer is. */
export async function hang(control: ViewRef, items: MenuItem[], beside = false) {
  const place = await control.measure();
  if (!place) return;
  const { x, y } = place.pagePosition;
  const { width, height } = place.bounds.size;
  await Menu.popup(items, beside ? { x: x + width + 6, y } : { x: x + 6, y: y + height + 4 });
}
