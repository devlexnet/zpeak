// The Skills section of Settings (switches and model downloads), the Console's "Play reads"
// switch, and a Skill's result on the Console screen.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { pretty, type Target } from "./keys";
import { $, reload, settings, type Phrases } from "./settings-view";

type Lang = "en" | "es" | "fr" | "it" | "pt";
type Model = "decision" | "language" | "keywords" | "whisper" | { translation: Lang };
export type ReadAs = "as_written" | "summary" | "explain" | "translate";

interface Translation {
  target: Lang;
  fallback: Lang;
  type_in: Lang | null;
}

const same = (a: Model, b: Model) => JSON.stringify(a) === JSON.stringify(b);

interface Switches {
  summarize: boolean;
  explain: boolean;
  command: boolean;
  language_model: boolean;
  translate: boolean;
  voice_phrases: boolean;
}

interface Status {
  switches: Switches;
  summary_length: "short" | "longer";
  language_installed: boolean;
  decision_installed: boolean;
  language_size: number;
  decision_size: number;
  keywords_installed: boolean;
  keywords_size: number;
  whisper_installed: boolean;
  whisper_size: number;
  downloading: { model: Model; read: number; total: number }[];
  translation: Translation;
  languages: { language: Lang; name: string; installed: boolean; size: number }[];
  local_tidy: boolean;
}

let status: Status;

const size = (bytes: number) =>
  bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.round(bytes / 1e6)} MB`;

/** Shows `text` under the Skills, or under the Whisper row in Languages for Whisper. */
function note(text: string, kind: "error" | "" = "", model?: Model) {
  const el = $(model === "whisper" ? "whisper-note" : "skills-note");
  el.textContent = text;
  el.dataset.kind = kind;
  el.hidden = model === "whisper" && !text;
}

async function set(change: Partial<Switches>) {
  status = await invoke<Status>("set_skills", { skills: { ...status.switches, ...change } });
  render();
}

/** Dictation's model pass on this Mac: a download button, its progress, or its switch. */
function tidyControl() {
  const el = $("tidy-control");
  const provider = !!settings?.provider.kind && settings.provider.cleanup;
  $("tidy-sub").textContent = provider
    ? "your Model Provider does this now; turn off its Tidy Dictation to use this instead"
    : "fixes false starts and misheard words when you finish; adds about a third of a second and keeps about 1.5 GB of memory in use until ten minutes after you dictate";
  if (!provider && (!status.language_installed || status.downloading.some((d) => same(d.model, "language")))) {
    modelControl(el, "language", status.language_installed, false, status.language_size, () => setTidy(true));
    return;
  }
  const box = document.createElement("input");
  box.type = "checkbox";
  box.checked = !provider && status.local_tidy && status.switches.language_model;
  box.disabled = provider;
  box.setAttribute("aria-label", "Tidy with the local language model");
  box.addEventListener("change", () => setTidy(box.checked));
  el.replaceChildren(box);
}

async function setTidy(on: boolean) {
  status = await invoke<Status>("set_local_tidy", { on });
  render();
}

/** A model's control: a download button, its progress, or its switch once installed. */
function modelControl(el: HTMLElement, model: Model, installed: boolean, on: boolean, total: number, before?: () => Promise<void>) {
  el.replaceChildren();
  const running = status.downloading.find((d) => same(d.model, model));
  if (running) {
    const bar = document.createElement("span");
    bar.className = "bar";
    const fill = document.createElement("i");
    fill.style.width = `${Math.round((running.read / running.total) * 100)}%`;
    bar.append(fill);
    const text = document.createElement("span");
    text.textContent = `${size(running.read)} of ${size(running.total)}`;
    const cancel = document.createElement("button");
    cancel.textContent = "Cancel";
    cancel.addEventListener("click", () => invoke("skill_cancel", { model }));
    el.append(bar, text, cancel);
  } else if (!installed) {
    const get = document.createElement("button");
    get.textContent = `Download ${size(total)}`;
    get.addEventListener("click", async () => {
      note("", "", model);
      if (before) await before();
      else if (model === "language") await set({ language_model: true });
      else if (model === "decision") await set({ command: true });
      else if (model === "keywords") await set({ voice_phrases: true });
      invoke("skill_download", { model });
    });
    el.append(get);
    // Your own Commands need no Decision Model: the switch works without the download.
    if (model === "decision" && settings?.commands?.length) {
      const box = document.createElement("input");
      box.type = "checkbox";
      box.checked = on;
      box.title = "On for your own Commands; download the model for the built-in ones";
      box.setAttribute("aria-label", "Commands");
      box.addEventListener("change", () => set({ command: box.checked }));
      el.append(box);
    }
  } else if (typeof model === "object" || model === "whisper") {
    const remove = document.createElement("button");
    remove.textContent = "Delete";
    remove.title =
      model === "whisper"
        ? "Delete Whisper; its languages need it downloaded again"
        : "Delete this language's models; it downloads again when used";
    remove.addEventListener("click", async () => {
      status = await invoke<Status>("skill_delete", { model });
      render();
    });
    el.append(remove);
  } else {
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = on;
    box.setAttribute(
      "aria-label",
      model === "language" ? "Local language model" : model === "keywords" ? "Voice Phrases" : "Commands",
    );
    box.addEventListener("change", async () => {
      if (model === "decision") return set({ command: box.checked });
      if (model === "keywords") return set({ voice_phrases: box.checked });
      await set({ language_model: box.checked });
      $("lm-off-confirm").hidden = box.checked;
    });
    el.append(box);
  }
}

function keyOf(target: Target) {
  const k = settings?.hotkeys.find(([t]) => t === target)?.[1];
  return k ? pretty(k) : "";
}

function render() {
  if (!status) return;
  const s = status.switches;
  const better = s.language_model && status.language_installed;
  $<HTMLInputElement>("skill-summarize").checked = s.summarize;
  $("summarize-key").textContent = keyOf("summarize");
  const length = $<HTMLSelectElement>("summary-length");
  length.value = status.summary_length;
  length.disabled = !s.summarize;
  const explain = $<HTMLInputElement>("skill-explain");
  explain.checked = s.explain && better;
  explain.disabled = !better;
  $("explain-key").textContent = better ? keyOf("explain") : "needs the language model";
  $("lm-size").textContent = size(status.language_size);
  $("dm-size").textContent = size(status.decision_size);
  $("lm-free").textContent = size(status.language_size);
  modelControl($("lm-control"), "language", status.language_installed, s.language_model, status.language_size);
  tidyControl();
  modelControl($("dm-control"), "decision", status.decision_installed, s.command, status.decision_size);
  $("kw-size").textContent = size(status.keywords_size);
  $("whisper-size").textContent = size(status.whisper_size);
  modelControl($("whisper-control"), "whisper", status.whisper_installed, true, status.whisper_size);
  modelControl($("kw-control"), "keywords", status.keywords_installed, s.voice_phrases, status.keywords_size);
  if (settings) {
    for (const key of ["start", "stop", "read"] as const) {
      const input = $<HTMLInputElement>(`phrase-${key}`);
      if (document.activeElement !== input) input.value = settings.phrases[key];
    }
  }

  // Translate: its switch, languages, and one row per downloadable language.
  $<HTMLInputElement>("skill-translate").checked = s.translate;
  $("translate-key").textContent = keyOf("translate");
  const target = $<HTMLSelectElement>("translate-target");
  const fallback = $<HTMLSelectElement>("translate-fallback");
  target.value = status.translation.target;
  fallback.value = status.translation.fallback;
  target.disabled = fallback.disabled = !s.translate;
  const rows = $("translate-languages");
  rows.replaceChildren(
    ...status.languages.map((l) => {
      const row = document.createElement("div");
      row.className = "row";
      const name = document.createElement("span");
      name.textContent = `${l.name} `;
      const sub = document.createElement("span");
      sub.className = "sub";
      sub.textContent = l.installed ? "downloaded" : `${size(l.size)}, downloads when first used`;
      name.append(sub);
      const control = document.createElement("span");
      control.className = "model";
      modelControl(control, { translation: l.language }, l.installed, true, l.size);
      row.append(name, control);
      return row;
    }),
  );
  const typeIn = $<HTMLSelectElement>("type-in");
  typeIn.value = status.translation.type_in ?? "";
  typeIn.disabled = !s.translate;

  // The Console's "Play reads" offers only the Skills that are on.
  const readAs = $<HTMLSelectElement>("read-as");
  const summaryOn = s.summarize;
  readAs.querySelector<HTMLOptionElement>('[value="summary"]')!.disabled = !summaryOn;
  readAs.querySelector<HTMLOptionElement>('[value="explain"]')!.disabled = !(s.explain && better);
  readAs.querySelector<HTMLOptionElement>('[value="translate"]')!.disabled = !s.translate;
  if (readAs.selectedOptions[0]?.disabled) readAs.value = "as_written";
}

/** What the Console's Play should do with the text box. */
export const readAs = () => $<HTMLSelectElement>("read-as").value as ReadAs;

/** Shows a Skill's result in place of the text box, or goes back to the text box. */
function showResult(result: [string, string] | null) {
  const glass = $("result").closest<HTMLElement>(".glass")!;
  if (!result) {
    delete glass.dataset.showing;
    $("result").setAttribute("aria-hidden", "true");
    return;
  }
  $("result-label").textContent = result[0];
  $("result-text").textContent = result[1];
  glass.dataset.showing = "result";
  $("result").removeAttribute("aria-hidden");
}

export function clearResult() {
  showResult(null);
}

export async function initSkills() {
  status = await invoke<Status>("skills_status");
  render();
  $<HTMLInputElement>("skill-summarize").addEventListener("change", (e) =>
    set({ summarize: (e.target as HTMLInputElement).checked }),
  );
  $<HTMLInputElement>("skill-explain").addEventListener("change", (e) =>
    set({ explain: (e.target as HTMLInputElement).checked }),
  );
  $<HTMLInputElement>("skill-translate").addEventListener("change", (e) =>
    set({ translate: (e.target as HTMLInputElement).checked }),
  );
  const setTranslation = async (change: Partial<Translation>) => {
    status = await invoke<Status>("set_translation", { translation: { ...status.translation, ...change } });
    render();
  };
  $<HTMLSelectElement>("translate-target").addEventListener("change", (e) =>
    setTranslation({ target: (e.target as HTMLSelectElement).value as Lang }),
  );
  $<HTMLSelectElement>("translate-fallback").addEventListener("change", (e) =>
    setTranslation({ fallback: (e.target as HTMLSelectElement).value as Lang }),
  );
  $<HTMLSelectElement>("type-in").addEventListener("change", (e) => {
    const value = (e.target as HTMLSelectElement).value;
    setTranslation({ type_in: value ? (value as Lang) : null });
  });
  $<HTMLSelectElement>("summary-length").addEventListener("change", (e) =>
    invoke("set_summary_length", { length: (e.target as HTMLSelectElement).value }),
  );
  $("lm-off-confirm").addEventListener("click", async (e) => {
    const choice = (e.target as HTMLElement).dataset.lmOff;
    if (!choice) return;
    $("lm-off-confirm").hidden = true;
    if (choice === "delete") {
      try {
        status = await invoke<Status>("skill_delete", { model: "language" });
        render();
      } catch (err) {
        note(String(err), "error");
      }
    }
  });
  listen<Status>("skills-changed", ({ payload }) => {
    status = payload;
    render();
  });
  listen<[Model, string]>("skill-download-error", ({ payload: [model, message] }) => {
    const name =
      model === "language"
        ? "language model"
        : model === "decision"
          ? "Commands model"
          : model === "keywords"
            ? "Voice Phrases model"
            : model === "whisper"
              ? "Whisper model"
              : `${model.translation} translation models`;
    note(`Couldn't download the ${name}: ${message}. Try again.`, "error", model);
  });
  document.addEventListener("settings-changed", render);
  $("phrases-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const phrases: Phrases = {
      start: $<HTMLInputElement>("phrase-start").value,
      stop: $<HTMLInputElement>("phrase-stop").value,
      read: $<HTMLInputElement>("phrase-read").value,
    };
    const el = $("phrases-note");
    try {
      await invoke<Phrases>("set_phrases", { phrases });
      el.textContent = "Saved.";
      el.dataset.kind = "";
      await reload();
    } catch (err) {
      el.textContent = String(err);
      el.dataset.kind = "error";
    }
  });
  try {
    const read = localStorage.getItem("read-as");
    if (read) $<HTMLSelectElement>("read-as").value = read;
  } catch {}
  $<HTMLSelectElement>("read-as").addEventListener("change", (e) => {
    try {
      localStorage.setItem("read-as", (e.target as HTMLSelectElement).value);
    } catch {}
  });
  render();

  // A Skill's result over the text box, sentence by sentence; a click goes back to the text.
  listen<[string, string] | null>("console-result", ({ payload }) => showResult(payload));
  // A Console opened to show a translation may have missed the event.
  const last = await invoke<[string, string] | null>("last_result");
  if (last) showResult(last);
  $("result").addEventListener("click", () => {
    clearResult();
    $("tape").focus();
  });
}
