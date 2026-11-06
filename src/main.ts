// Settings window: Hotkeys, Vocabulary and Read Aloud speed.
import { invoke } from "@tauri-apps/api/core";

type Target = "read_aloud" | "dictation";
interface Settings {
  hotkeys: [Target, string][];
  vocabulary: string[];
  speed: number;
}

const LABELS: Record<Target, string> = { read_aloud: "Read Aloud", dictation: "Dictation" };
const MOD_SYMBOLS: Record<string, string> = { control: "⌃", alt: "⌥", shift: "⇧", super: "⌘" };
const MOD_ORDER = ["control", "alt", "shift", "super"];

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
let settings: Settings;

/** "control+alt+KeyD" → "⌃⌥D" */
function pretty(accelerator: string): string {
  const parts = accelerator.split("+");
  const key = parts.pop()!;
  const mods = parts.map((m) => m.toLowerCase()).sort((a, b) => MOD_ORDER.indexOf(a) - MOD_ORDER.indexOf(b));
  const label = key.replace(/^Key/, "").replace(/^Digit/, "").replace(/^Arrow/, "");
  return mods.map((m) => MOD_SYMBOLS[m] ?? m).join("") + label;
}

function accelerator(e: KeyboardEvent): string | null {
  if (["Control", "Alt", "Shift", "Meta"].includes(e.key)) return null;
  const mods = [e.ctrlKey && "Control", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean);
  return [...mods, e.code].join("+");
}

function note(text: string, kind: "error" | "warn" | "" = "") {
  const el = $("hotkey-note");
  el.textContent = text;
  el.dataset.kind = kind;
}

function renderHotkeys() {
  const rows = $("hotkeys");
  rows.replaceChildren();
  for (const [target, keys] of settings.hotkeys) {
    const row = document.createElement("div");
    row.className = "row";
    const name = document.createElement("span");
    name.textContent = LABELS[target];
    const button = document.createElement("button");
    button.className = "keys";
    button.textContent = pretty(keys);
    button.title = "Click, then press the new keys";
    button.addEventListener("click", () => record(target, button));
    row.append(name, button);
    rows.append(row);
  }
}

function record(target: Target, button: HTMLButtonElement) {
  button.textContent = "Press keys…";
  button.classList.add("recording");
  note("Press the new combination, or Esc to keep the current one.");
  const onKey = async (e: KeyboardEvent) => {
    e.preventDefault();
    if (e.key === "Escape") return done();
    const acc = accelerator(e);
    if (!acc) return;
    try {
      const warning = await invoke<string | null>("set_hotkey", { target, accelerator: acc });
      settings = await invoke<Settings>("get_settings");
      note(warning ?? "", warning ? "warn" : "");
    } catch (err) {
      note(String(err), "error");
    }
    done();
  };
  const done = () => {
    window.removeEventListener("keydown", onKey, true);
    button.classList.remove("recording");
    renderHotkeys();
  };
  window.addEventListener("keydown", onKey, true);
}

function renderVocabulary() {
  const list = $("vocab");
  list.replaceChildren();
  for (const word of settings.vocabulary) {
    const chip = document.createElement("li");
    chip.textContent = word;
    const remove = document.createElement("button");
    remove.textContent = "×";
    remove.setAttribute("aria-label", `Remove ${word}`);
    remove.addEventListener("click", () => saveVocabulary(settings.vocabulary.filter((w) => w !== word)));
    chip.append(remove);
    list.append(chip);
  }
}

async function saveVocabulary(words: string[]) {
  settings.vocabulary = words;
  renderVocabulary();
  await invoke("set_vocabulary", { words });
}

$("vocab-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const input = $<HTMLInputElement>("vocab-input");
  const word = input.value.trim();
  input.value = "";
  if (word && !settings.vocabulary.includes(word)) saveVocabulary([...settings.vocabulary, word]);
});

const speed = $<HTMLInputElement>("speed");
speed.addEventListener("input", () => {
  $("speed-value").textContent = `${Number(speed.value).toFixed(2)}×`;
});
speed.addEventListener("change", () => invoke("set_speed", { speed: Number(speed.value) }));

invoke<Settings>("get_settings").then((s) => {
  settings = s;
  renderHotkeys();
  renderVocabulary();
  speed.value = String(s.speed);
  $("speed-value").textContent = `${s.speed.toFixed(2)}×`;
});
