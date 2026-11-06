// Read Aloud for text marked inside Zpeak's own windows, which the core can't
// read through Accessibility.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

function marked(): string {
  const el = document.activeElement;
  if (el instanceof HTMLTextAreaElement || el instanceof HTMLInputElement) {
    return el.value.slice(el.selectionStart ?? 0, el.selectionEnd ?? 0);
  }
  return window.getSelection()?.toString() ?? "";
}

listen("read-selection", () => invoke("read_text", { text: marked() }));
