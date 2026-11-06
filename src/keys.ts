// Hotkey display and capture, shared by Settings and Setup.

export type Target = "read_aloud" | "dictation";

export const LABELS: Record<Target, string> = { read_aloud: "Read Aloud", dictation: "Dictation" };
const MOD_SYMBOLS: Record<string, string> = { control: "⌃", alt: "⌥", shift: "⇧", super: "⌘" };
const MOD_ORDER = ["control", "alt", "shift", "super"];

/** "control+alt+KeyD" → "⌃⌥D" */
export function pretty(accelerator: string): string {
  const parts = accelerator.split("+");
  const key = parts.pop()!;
  const mods = parts.map((m) => m.toLowerCase()).sort((a, b) => MOD_ORDER.indexOf(a) - MOD_ORDER.indexOf(b));
  const label = key.replace(/^Key/, "").replace(/^Digit/, "").replace(/^Arrow/, "");
  return mods.map((m) => MOD_SYMBOLS[m] ?? m).join("") + label;
}

/** The accelerator for a key press, or null while only modifiers are down. */
export function accelerator(e: KeyboardEvent): string | null {
  if (["Control", "Alt", "Shift", "Meta"].includes(e.key)) return null;
  const mods = [e.ctrlKey && "Control", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean);
  return [...mods, e.code].join("+");
}
