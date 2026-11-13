// The Skills section of Settings (switches and model downloads), the Console's "Play reads"
// switch, and a Skill's result on the Console screen.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { pretty, type Target } from "./keys";
import { $, settings } from "./settings-view";

type Model = "decision" | "language";
export type ReadAs = "as_written" | "summary" | "explain";

interface Switches {
  summarize: boolean;
  explain: boolean;
  command: boolean;
  language_model: boolean;
}

interface Status {
  switches: Switches;
  summary_length: "short" | "longer";
  language_installed: boolean;
  decision_installed: boolean;
  language_size: number;
  decision_size: number;
  downloading: { model: Model; read: number; total: number }[];
}

let status: Status;

const size = (bytes: number) =>
  bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.round(bytes / 1e6)} MB`;

function note(text: string, kind: "error" | "" = "") {
  const el = $("skills-note");
  el.textContent = text;
  el.dataset.kind = kind;
}

async function set(change: Partial<Switches>) {
  status = await invoke<Status>("set_skills", { skills: { ...status.switches, ...change } });
  render();
}

/** A model's control: a download button, its progress, or its switch once installed. */
function modelControl(el: HTMLElement, model: Model, installed: boolean, on: boolean, total: number) {
  el.replaceChildren();
  const running = status.downloading.find((d) => d.model === model);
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
      note("");
      await set(model === "language" ? { language_model: true } : { command: true });
      invoke("skill_download", { model });
    });
    el.append(get);
  } else {
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = on;
    box.setAttribute("aria-label", model === "language" ? "Local language model" : "Commands");
    box.addEventListener("change", async () => {
      if (model === "decision") return set({ command: box.checked });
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
  modelControl($("dm-control"), "decision", status.decision_installed, s.command, status.decision_size);

  // The Console's "Play reads" offers only the Skills that are on.
  const readAs = $<HTMLSelectElement>("read-as");
  const summaryOn = s.summarize;
  readAs.querySelector<HTMLOptionElement>('[value="summary"]')!.disabled = !summaryOn;
  readAs.querySelector<HTMLOptionElement>('[value="explain"]')!.disabled = !(s.explain && better);
  if (readAs.selectedOptions[0]?.disabled) readAs.value = "as_written";
}

/** What the Console's Play should do with the text box. */
export const readAs = () => $<HTMLSelectElement>("read-as").value as ReadAs;

export function clearResult() {
  $("result").hidden = true;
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
    const name = model === "language" ? "language model" : "Commands model";
    note(`Couldn't download the ${name}: ${message}. Try again.`, "error");
  });
  document.addEventListener("settings-changed", render);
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
  listen<[string, string] | null>("console-result", ({ payload }) => {
    if (!payload) return clearResult();
    $("result-label").textContent = payload[0];
    $("result-text").textContent = payload[1];
    $("result").hidden = false;
  });
  $("result").addEventListener("click", () => {
    clearResult();
    $("tape").focus();
  });
}
