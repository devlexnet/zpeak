// Settings → Model Provider. The API key goes straight to the Keychain and is never read back.
import { invoke } from "@tauri-apps/api/core";
import { $, reload, settings, type Provider, type ProviderKind } from "./settings-view";

const URLS: Record<ProviderKind, string> = {
  ollama: "http://localhost:11434",
  anthropic: "https://api.anthropic.com",
  open_ai: "https://api.openai.com/v1",
};
const MODELS: Record<ProviderKind, string> = {
  ollama: "e.g. qwen3:4b-instruct",
  anthropic: "claude-opus-5-5",
  open_ai: "e.g. gpt-5-mini",
};

const kind = () => $<HTMLSelectElement>("mp-kind");
const note = (text: string) => ($("mp-note").textContent = text);

function current(): Provider {
  const k = (kind().value || null) as ProviderKind | null;
  return {
    kind: k,
    url: $<HTMLInputElement>("mp-url").value.trim(),
    model: $<HTMLInputElement>("mp-model").value.trim(),
    cleanup: $<HTMLInputElement>("mp-cleanup").checked,
    answers: $<HTMLInputElement>("mp-answers").checked,
    nearby_text: $<HTMLInputElement>("mp-nearby").checked,
  };
}

async function save() {
  await invoke("set_provider", { provider: current() });
  await reload();
}

async function showKey(k: ProviderKind) {
  const has = await invoke<boolean>("provider_has_key", { kind: k });
  $("mp-key-state").textContent = has
    ? "saved in the Keychain"
    : k === "anthropic"
      ? "needed"
      : "only if the server asks for one";
  $<HTMLInputElement>("mp-key").placeholder = has ? "Paste a new key to replace it" : "Paste a key";
}

async function suggestModels(k: ProviderKind) {
  const list = $("mp-models");
  const names =
    k === "ollama"
      ? await invoke<string[]>("ollama_models", { url: $<HTMLInputElement>("mp-url").value })
      : k === "anthropic"
        ? ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"]
        : [];
  list.replaceChildren(...names.map((n) => Object.assign(document.createElement("option"), { value: n })));
  if (k === "ollama" && !names.length) note("Ollama isn't running, or has no models pulled yet.");
}

/** The status line: "Local · offline" until a provider that leaves this Mac is set. */
export function renderWhere() {
  const k = settings?.provider?.kind;
  $("where").textContent =
    k === "anthropic" ? "Anthropic · online" : k === "open_ai" ? "Provider · online" : k === "ollama" ? "Local · Ollama" : "Local · offline";
}

export function renderProvider() {
  const p = settings.provider;
  kind().value = p.kind ?? "";
  $<HTMLInputElement>("mp-url").value = p.url;
  $<HTMLInputElement>("mp-model").value = p.model;
  $<HTMLInputElement>("mp-cleanup").checked = p.cleanup;
  $<HTMLInputElement>("mp-answers").checked = p.answers;
  $<HTMLInputElement>("mp-nearby").checked = p.nearby_text;
  shape();
}

/** Shows the fields the chosen kind uses. */
function shape() {
  const k = (kind().value || null) as ProviderKind | null;
  $("mp-details").hidden = !k;
  if (!k) return;
  $<HTMLInputElement>("mp-url").placeholder = URLS[k];
  $<HTMLInputElement>("mp-model").placeholder = MODELS[k];
  $("mp-key-form").hidden = k === "ollama";
  if (k !== "ollama") showKey(k);
  suggestModels(k);
}

export function initProvider() {
  kind().addEventListener("change", async () => {
    note("");
    const k = kind().value as ProviderKind | "";
    // A new kind starts from its own defaults, with both uses on.
    if (k && k !== settings.provider.kind) {
      $<HTMLInputElement>("mp-url").value = "";
      $<HTMLInputElement>("mp-model").value = k === "anthropic" ? "claude-opus-5-5" : "";
      $<HTMLInputElement>("mp-cleanup").checked = true;
      $<HTMLInputElement>("mp-answers").checked = true;
      // Allowed for one provider is not allowed for another.
      $<HTMLInputElement>("mp-nearby").checked = false;
    }
    shape();
    await save();
  });
  for (const id of ["mp-url", "mp-model"]) $(id).addEventListener("change", save);
  for (const id of ["mp-cleanup", "mp-answers", "mp-nearby"]) $(id).addEventListener("change", save);
  $("mp-url").addEventListener("change", () => kind().value && suggestModels(kind().value as ProviderKind));
  $("mp-key-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const input = $<HTMLInputElement>("mp-key");
    const k = kind().value as ProviderKind;
    try {
      await invoke("set_provider_key", { kind: k, key: input.value });
      note(input.value.trim() ? "Key saved in the Keychain." : "Key removed.");
    } catch (err) {
      note(String(err));
    }
    input.value = "";
    showKey(k);
  });
  $("mp-test").addEventListener("click", async () => {
    note("Testing…");
    try {
      const ms = await invoke<number>("test_provider", { provider: current() });
      note(`It answered in ${ms} ms.`);
    } catch (err) {
      note(String(err));
    }
  });
}
