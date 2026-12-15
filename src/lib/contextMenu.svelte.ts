// In-app context menus. Native GTK menus popped up from WebKitGTK open in the wrong
// place and close on mouse-up, so menus are drawn by the app itself.
import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";

export type MenuItem = { label: string; action: () => void; enabled?: boolean; danger?: boolean; shortcut?: string };
export type MenuEntry = MenuItem | "separator" | false | null | undefined;

class MenuState {
  open = $state(false);
  x = $state(0);
  y = $state(0);
  items = $state<(MenuItem | "separator")[]>([]);

  show(x: number, y: number, entries: MenuEntry[]) {
    const clean = entries.filter((e): e is MenuItem | "separator" => !!e);
    // drop leading, trailing and doubled separators
    const items = clean.filter(
      (e, i) => e !== "separator" || (i > 0 && i < clean.length - 1 && clean[i - 1] !== "separator"),
    );
    if (!items.length) return this.close();
    this.items = items;
    this.x = x;
    this.y = y;
    this.open = true;
  }

  close() {
    this.open = false;
  }
}

export const menu = new MenuState();

/** Opens a menu at the pointer and stops the app-wide fallback. */
export function contextMenu(e: MouseEvent, entries: MenuEntry[]) {
  e.preventDefault();
  e.stopPropagation();
  menu.show(e.clientX, e.clientY, entries);
}

type Field = HTMLInputElement | HTMLTextAreaElement;

function replaceSelection(field: Field, text: string) {
  field.focus();
  field.setRangeText(text, field.selectionStart ?? 0, field.selectionEnd ?? 0, "end");
  field.dispatchEvent(new Event("input", { bubbles: true }));
}

function fieldMenu(field: Field): MenuEntry[] {
  const selected = field.value.slice(field.selectionStart ?? 0, field.selectionEnd ?? 0);
  const editable = !field.readOnly && !field.disabled;
  return [
    editable && { label: "Cut", shortcut: "Ctrl+X", enabled: !!selected, action: () => (writeText(selected), replaceSelection(field, "")) },
    { label: "Copy", shortcut: "Ctrl+C", enabled: !!selected, action: () => writeText(selected) },
    editable && { label: "Paste", shortcut: "Ctrl+V", action: async () => replaceSelection(field, (await readText()) ?? "") },
    "separator",
    { label: "Select All", shortcut: "Ctrl+A", enabled: !!field.value, action: () => (field.focus(), field.select()) },
  ];
}

/** App-wide fallback: text fields get Cut/Copy/Paste, selected text gets Copy, the rest nothing. */
export function installContextMenuFallback() {
  const onContext = (e: MouseEvent) => {
    e.preventDefault();
    const t = e.target as HTMLElement | null;
    const field = t?.closest("input, textarea") as Field | null;
    const text = window.getSelection()?.toString() ?? "";
    if (field && !["checkbox", "radio"].includes(field.type)) menu.show(e.clientX, e.clientY, fieldMenu(field));
    else if (text) menu.show(e.clientX, e.clientY, [{ label: "Copy", shortcut: "Ctrl+C", action: () => writeText(text) }]);
    else menu.close();
  };
  window.addEventListener("contextmenu", onContext);
  return () => window.removeEventListener("contextmenu", onContext);
}
