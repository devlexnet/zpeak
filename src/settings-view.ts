// The Console's Settings view: Hotkeys, Read Aloud, Dictation, History and Vocabulary
// (Skills are in skills-view.ts).
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { LABELS, pretty, recordHotkey, type Target } from "./keys";
import { microphonePicker } from "./microphones";

export interface Pronunciation {
  word: string;
  say: string;
  match_case: boolean;
}

export interface Settings {
  enabled: boolean;
  hotkeys: [Target, string][];
  vocabulary: string[];
  speed: number;
  volume: number;
  voice: string;
  pronunciations: Pronunciation[];
  history: boolean;
  retention: "week" | "month" | "year" | "forever";
  type_live: boolean;
  screen_context: boolean;
  learn_words: boolean;
  styles: Record<AppGroup, "formal" | "casual" | "very_casual">;
  read_copied: boolean;
  check_updates: boolean;
  commands: OwnCommand[];
  provider: Provider;
  languages: string[];
  dictation_language: string;
  phrases: Phrases;
  indicator: string;
}

const APP_GROUPS = ["messages", "mail", "terminals", "other"] as const;
type AppGroup = (typeof APP_GROUPS)[number];

export type ProviderKind = "ollama" | "anthropic" | "open_ai";

export interface Provider {
  kind: ProviderKind | null;
  url: string;
  model: string;
  cleanup: boolean;
  answers: boolean;
  nearby_text: boolean;
}

export type CommandKind = "link" | "app" | "file" | "shortcut" | "type";

export interface OwnCommand {
  phrase: string;
  does: { kind: CommandKind; target: string };
  ask: boolean;
}

export interface Phrases {
  start: string;
  stop: string;
  read: string;
}

export interface VoiceInfo {
  name: string;
  label: string;
  panel: boolean;
}

export const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

/** Settings as last loaded; views re-read it after "settings-changed". */
export let settings: Settings;

export async function reload(): Promise<Settings> {
  settings = await invoke<Settings>("get_settings");
  document.dispatchEvent(new Event("settings-changed"));
  return settings;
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

let stopRecording: (() => void) | undefined;

function record(target: Target, button: HTMLButtonElement) {
  stopRecording?.();
  button.classList.add("recording");
  note("Press the new combination, or Esc to keep the current one. Keys or a side mouse button both work. If nothing shows up, another app already uses it.");
  stopRecording = recordHotkey(
    (keys) => (button.textContent = keys),
    async (acc) => {
      stopRecording = undefined;
      if (acc) {
        try {
          const warning = await invoke<string | null>("set_hotkey", { target, accelerator: acc });
          await reload();
          note(warning ?? "", warning ? "warn" : "");
        } catch (err) {
          note(String(err), "error");
        }
      } else {
        note("");
      }
      button.classList.remove("recording");
      renderHotkeys();
    },
  );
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

/** Fills a Voice menu. `all` lists every Voice; otherwise the panel's pair plus the current one. */
export function fillVoices(select: HTMLSelectElement, voices: VoiceInfo[], all: boolean) {
  const shown = voices.filter((v) => all || v.panel || v.name === settings.voice);
  // The panel shows "English (American) Male", without Settings' rank number, which wouldn't fit.
  const label = (v: VoiceInfo) => (all ? v.label : v.label.replace(/ \d+$/, ""));
  select.replaceChildren(...shown.map((v) => new Option(label(v), v.name)));
  select.value = settings.voice;
}

export async function chooseVoice(name: string) {
  await invoke("set_voice", { voice: name });
  await reload();
}

function historyOff() {
  const box = $("history-off-confirm");
  invoke<number>("history_count").then((n) => {
    if (n === 0) return setHistory(false, false);
    $("history-off-text").textContent = `Also delete the ${n} saved Dictation${n === 1 ? "" : "s"}?`;
    box.hidden = false;
  });
}

async function setHistory(on: boolean, remove: boolean) {
  await invoke("set_history", { on, delete: remove });
  $("history-off-confirm").hidden = true;
  await reload();
}

export function initSettings(voices: VoiceInfo[]) {
  $("vocab-form").addEventListener("submit", (e) => {
    e.preventDefault();
    const input = $<HTMLInputElement>("vocab-input");
    const word = input.value.trim();
    input.value = "";
    if (word && !settings.vocabulary.includes(word)) saveVocabulary([...settings.vocabulary, word]);
  });

  const speed = $<HTMLInputElement>("speed");
  speed.addEventListener("input", () => ($("speed-value").textContent = `${Number(speed.value).toFixed(2)}×`));
  speed.addEventListener("change", () => invoke("set_speed", { speed: Number(speed.value) }));

  const voice = $<HTMLSelectElement>("voice-all");
  voice.addEventListener("change", () => chooseVoice(voice.value));

  const historyOn = $<HTMLInputElement>("history-on");
  historyOn.addEventListener("change", () => (historyOn.checked ? setHistory(true, false) : historyOff()));
  $("history-off-confirm").addEventListener("click", async (e) => {
    const choice = (e.target as HTMLElement).dataset.off;
    if (choice === "keep") return setHistory(false, false);
    if (choice === "export") {
      try {
        await invoke("history_export");
      } catch (err) {
        $("history-off-text").textContent = `Export failed: ${err}. Nothing was deleted.`;
        return;
      }
    }
    if (choice) setHistory(false, true);
  });
  const retention = $<HTMLSelectElement>("retention");
  retention.addEventListener("change", async () => {
    await invoke("set_retention", { retention: retention.value });
    await reload();
  });

  microphonePicker($<HTMLSelectElement>("mic-all"));

  const place = $<HTMLSelectElement>("indicator-place");
  place.addEventListener("change", async () => {
    await invoke("set_indicator_place", { place: place.value });
    await reload();
  });

  const checkUpdates = $<HTMLInputElement>("check-updates");
  checkUpdates.addEventListener("change", async () => {
    await invoke("set_check_updates", { on: checkUpdates.checked });
    await reload();
  });

  const readCopied = $<HTMLInputElement>("read-copied");
  readCopied.addEventListener("change", async () => {
    await invoke("set_read_copied", { on: readCopied.checked });
    await reload();
  });

  const typeLive = $<HTMLInputElement>("type-live");
  typeLive.addEventListener("change", async () => {
    await invoke("set_type_live", { on: typeLive.checked });
    await reload();
  });

  const screenContext = $<HTMLInputElement>("screen-context");
  screenContext.addEventListener("change", async () => {
    await invoke("set_screen_context", { on: screenContext.checked });
    await reload();
  });

  const learnWords = $<HTMLInputElement>("learn-words");
  learnWords.addEventListener("change", async () => {
    await invoke("set_learn_words", { on: learnWords.checked });
    await reload();
  });
  // A learned word joins the list at once, so editing the Vocabulary here can't drop it.
  listen("vocabulary-learned", reload);

  const styleOf = (group: AppGroup) => $<HTMLSelectElement>(`style-${group}`);
  for (const group of APP_GROUPS) {
    styleOf(group).addEventListener("change", async () => {
      const styles = Object.fromEntries(APP_GROUPS.map((g) => [g, styleOf(g).value]));
      await invoke("set_styles", { styles });
      await reload();
    });
  }

  document.addEventListener("settings-changed", () => {
    renderHotkeys();
    renderVocabulary();
    speed.value = String(settings.speed);
    $("speed-value").textContent = `${settings.speed.toFixed(2)}×`;
    fillVoices(voice, voices, true);
    historyOn.checked = settings.history;
    typeLive.checked = settings.type_live;
    screenContext.checked = settings.screen_context;
    learnWords.checked = settings.learn_words;
    for (const group of APP_GROUPS) styleOf(group).value = settings.styles[group];
    readCopied.checked = settings.read_copied;
    checkUpdates.checked = settings.check_updates;
    place.value = settings.indicator;
    if (settings.history) $("history-off-confirm").hidden = true;
    retention.value = settings.retention;
    retention.disabled = !settings.history;
  });
}
