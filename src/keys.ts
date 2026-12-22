// Hotkey display and capture, shared by Settings and Setup.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Target = "read_aloud" | "dictation" | "summarize" | "explain" | "translate" | "dictation_other" | "power";

export const LABELS: Record<Target, string> = { read_aloud: "Read Aloud", dictation: "Dictation", summarize: "Summarize", explain: "Explain", translate: "Translate", dictation_other: "Dictation, second language", power: "Zpeak on or off" };
const MOD_SYMBOLS: Record<string, string> = { control: "⌃", alt: "⌥", shift: "⇧", super: "⌘" };
const MOD_ORDER = ["control", "alt", "shift", "super"];

/** "control+alt+KeyD" → "⌃⌥D", "Mouse4" → "Mouse 4" */
export function pretty(accelerator: string): string {
  const parts = accelerator.split("+");
  const key = parts.pop()!;
  const mods = parts.map((m) => m.toLowerCase()).sort((a, b) => MOD_ORDER.indexOf(a) - MOD_ORDER.indexOf(b));
  const label = key.replace(/^Key/, "").replace(/^Digit/, "").replace(/^Arrow/, "").replace(/^Mouse(\d+)$/, "Mouse $1");
  return mods.map((m) => MOD_SYMBOLS[m] ?? m).join("") + label;
}

/** The accelerator for a key press, or null while only modifiers are down. */
export function accelerator(e: KeyboardEvent): string | null {
  if (["Control", "Alt", "Shift", "Meta"].includes(e.key)) return null;
  const mods = [e.ctrlKey && "Control", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean);
  return [...mods, e.code].join("+");
}

/** The modifiers held during `e`, as symbols, e.g. "⌃⌥". */
function heldMods(e: KeyboardEvent): string {
  return [e.ctrlKey && "⌃", e.altKey && "⌥", e.shiftKey && "⇧", e.metaKey && "⌘"].filter(Boolean).join("");
}

/**
 * Records the next Hotkey from the keyboard or a mouse button beyond the main
 * two (the core watches those). `show` gets the keys held so far,
 * so the user sees what they press; bare modifiers keep it listening. `done`
 * gets the accelerator, or null when Esc cancels. Returns a function that stops
 * recording without calling `done`.
 */
export function recordHotkey(show: (keys: string) => void, done: (accelerator: string | null) => void): () => void {
  const onKey = (e: KeyboardEvent) => {
    e.preventDefault();
    e.stopPropagation();
    if (e.type === "keydown" && e.key === "Escape" && !heldMods(e)) return finish(null);
    const acc = e.type === "keydown" ? accelerator(e) : null;
    if (acc) return finish(acc);
    show(heldMods(e) ? `${heldMods(e)}…` : "Press keys…");
  };
  const unlisten = listen<string>("mouse-hotkey", ({ payload }) => finish(payload));
  const stop = () => {
    window.removeEventListener("keydown", onKey, true);
    window.removeEventListener("keyup", onKey, true);
    invoke("record_mouse", { on: false });
    unlisten.then((f) => f());
  };
  const finish = (acc: string | null) => {
    stop();
    if (acc) show(pretty(acc));
    done(acc);
  };
  window.addEventListener("keydown", onKey, true);
  window.addEventListener("keyup", onKey, true);
  invoke("record_mouse", { on: true });
  show("Press keys…");
  return stop;
}
