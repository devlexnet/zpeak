// Settings → Dictation → Languages: the languages the user dictates in, the Dictation Hotkey's
// language, and the Whisper download for languages Parakeet doesn't know (SPEC → Languages).
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { $, reload, settings } from "./settings-view";

interface Listed {
  code: string;
  name: string;
  built_in: boolean;
}

let all: Listed[] = [];
const byCode = (code: string) => all.find((l) => l.code === code);
const nameOf = (code: string) => byCode(code)?.name ?? code;
const needsWhisper = (code: string) => byCode(code)?.built_in === false;

async function save(languages: string[], chosen: string) {
  await invoke("set_languages", { languages, chosen });
  await reload();
}

function renderList() {
  const list = $("lang-list");
  const langs = settings.languages;
  list.replaceChildren(
    ...langs.map((code, i) => {
      const chip = document.createElement("li");
      const label = document.createElement("span");
      label.textContent = nameOf(code) + (i === 0 ? " · main" : i === 1 ? " · second" : "");
      chip.append(label);
      if (i > 0) {
        const up = document.createElement("button");
        up.textContent = "↑";
        up.title = i === 1 ? "Make this your main language" : "Make this your second language";
        up.setAttribute("aria-label", `Move ${nameOf(code)} up`);
        up.addEventListener("click", () => {
          const next = [...langs];
          [next[i - 1], next[i]] = [next[i], next[i - 1]];
          save(next, settings.dictation_language);
        });
        chip.append(up);
      }
      if (langs.length > 1) {
        const remove = document.createElement("button");
        remove.textContent = "×";
        remove.setAttribute("aria-label", `Remove ${nameOf(code)}`);
        remove.addEventListener("click", () => save(langs.filter((l) => l !== code), settings.dictation_language));
        chip.append(remove);
      }
      return chip;
    }),
  );
}

function renderAdd() {
  const add = $<HTMLSelectElement>("lang-add");
  const options = all
    .filter((l) => !settings.languages.includes(l.code))
    .map((l) => new Option(`${l.name}${l.built_in ? "" : " · Whisper"}`, l.code));
  add.replaceChildren(new Option("Add a language…", ""), ...options);
}

function renderChosen() {
  const chosen = $<HTMLSelectElement>("lang-chosen");
  const langs = settings.languages;
  $("lang-chosen-row").hidden = langs.length < 2;
  chosen.replaceChildren(...langs.map((c) => new Option(nameOf(c), c)), new Option("Auto-detect", "auto"));
  chosen.value = settings.dictation_language;
}

function renderNote() {
  const langs = settings.languages;
  const whisper = langs.filter(needsWhisper);
  $("whisper-row").hidden = whisper.length === 0;
  $("whisper-for").textContent = whisper.map(nameOf).join(", ");
  const notes: string[] = [];
  if (whisper.length) {
    notes.push(
      `${whisper.map(nameOf).join(", ")} ${whisper.length === 1 ? "needs" : "need"} Whisper, which types each phrase when you pause rather than as you speak.`,
    );
  }
  if (settings.dictation_language === "auto" && whisper.length === langs.length) {
    notes.push("Auto-detect: Whisper tells these languages apart by itself.");
  } else if (settings.dictation_language === "auto" && whisper.length) {
    notes.push(
      `Auto-detect listens to your first seconds: built-in languages stay as fast as before, and Whisper takes over for ${whisper.map(nameOf).join(", ")}.`,
    );
  } else if (settings.dictation_language === "auto") {
    notes.push("Auto-detect: Parakeet tells these languages apart by itself.");
  }
  if (!whisper.length && langs.length === 1) {
    notes.push("Add a language you also dictate in. Languages without “Whisper” are built in; the rest need one 770 MB download.");
  }
  $("lang-note").textContent = notes.join(" ");
}

export function renderLanguages() {
  if (!settings || !all.length) return;
  renderList();
  renderAdd();
  renderChosen();
  renderNote();
}

export async function initLanguages() {
  all = await invoke<Listed[]>("language_list");
  $("lang-form").addEventListener("submit", (e) => {
    e.preventDefault();
    const code = $<HTMLSelectElement>("lang-add").value;
    if (code) save([...settings.languages, code], settings.dictation_language);
  });
  $<HTMLSelectElement>("lang-chosen").addEventListener("change", async (e) => {
    await invoke("set_dictation_language", { language: (e.target as HTMLSelectElement).value });
    await reload();
  });
  // The Tray's Dictation Language menu.
  listen("languages-changed", () => reload());
  document.addEventListener("settings-changed", renderLanguages);
  renderLanguages();
}
