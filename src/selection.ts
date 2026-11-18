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

// The payload is the Skill the Hotkey asked for ("as_written", "summary" or "explain").
listen<string>("read-selection", ({ payload }) => invoke("read_text", { text: marked(), skill: payload }));
