// Setup: guided first-run steps. Each step reads live status from the core.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { LABELS, pretty, recordHotkey, type Target } from "./keys";
import { microphonePicker } from "./microphones";
import "./selection";

type Model =
  | { state: "missing" | "installed" }
  | { state: "downloading"; read: number; total: number }
  | { state: "failed"; message: string };

interface Status {
  in_applications: boolean;
  accessibility: boolean;
  microphone: "granted" | "denied" | "undetermined";
  model: Model;
  model_name: string;
  model_size: number;
  hotkeys: [Target, string][];
}

/** How long a Hotkey check waits before suggesting another combination. */
const HOTKEY_WAIT_MS = 6000;

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const sections = [...document.querySelectorAll<HTMLElement>("section[data-step]")];
let step = 0;
let status: Status;
let poll: number | undefined;
const heard = new Set<Target>();
let hotkeyTimer: number | undefined;
/** Stops the Hotkey recorder, while one is running. */
let stopRecording: (() => void) | undefined;

const mb = (bytes: number) => `${Math.round(bytes / 1e6)} MB`;

function keyFor(target: Target) {
  return pretty(status.hotkeys.find(([t]) => t === target)?.[1] ?? "");
}

function setStatus(el: HTMLElement, ok: boolean, text: string) {
  el.dataset.ok = String(ok);
  el.textContent = text;
}

// Which steps may be left with Continue.
function canContinue(): boolean {
  switch (sections[step].dataset.step) {
    case "welcome":
      return status.in_applications;
    case "accessibility":
      return status.accessibility;
    default:
      return true;
  }
}

async function refresh() {
  status = await invoke<Status>("setup_status");
  render();
}

function render() {
  const name = sections[step].dataset.step;
  sections.forEach((s, i) => (s.hidden = i !== step));
  [...$("dots").children].forEach((d, i) => {
    (d as HTMLElement).dataset.state = i < step ? "done" : i === step ? "current" : "";
  });
  $("back").hidden = step === 0;
  $<HTMLButtonElement>("next").textContent = name === "done" ? "Finish" : "Continue";
  // Looks disabled but stays clickable: a click re-checks first (see the Continue handler).
  $("next").setAttribute("aria-disabled", String(!canContinue()));

  switch (name) {
    case "welcome":
      $("move-app").hidden = status.in_applications;
      $("welcome-keys").replaceChildren(
        ...status.hotkeys.flatMap(([t, k]) => [label(LABELS[t]), kbd(pretty(k))]),
      );
      break;
    case "accessibility":
      setStatus($("ax-status"), status.accessibility, status.accessibility ? "Accessibility is on" : "Waiting for permission…");
      $("ax-open").hidden = status.accessibility;
      break;
    case "microphone": {
      const mic = status.microphone;
      setStatus($("mic-status"), mic === "granted", { granted: "Microphone is on", denied: "Microphone is blocked", undetermined: "Not asked yet" }[mic]);
      $("mic-allow").textContent = mic === "denied" ? "Open Microphone settings" : "Allow microphone";
      $("mic-allow").hidden = mic === "granted";
      $("mic-meter").hidden = $("mic-hint").hidden = $("mic-pick").hidden = mic !== "granted";
      break;
    }
    case "model":
      renderModel(status.model);
      $("model-credit").textContent = `${status.model_name} · CC-BY-4.0 · ${mb(status.model_size)}`;
      break;
    case "hotkeys":
      renderHotkeys();
      break;
    case "try":
      $("try-read-key").textContent = keyFor("read_aloud");
      $("try-dictate-help").textContent =
        status.model.state === "installed"
          ? `Click the box, press ${keyFor("dictation")}, say a sentence, and press it again.`
          : "Available as soon as the speech model has downloaded.";
      break;
  }
}

function renderModel(model: Model) {
  const fill = $("model-fill");
  const line = $("model-line");
  $("model-retry").hidden = model.state !== "failed";
  switch (model.state) {
    case "installed":
      fill.style.width = "100%";
      setStatus(line, true, "Installed");
      break;
    case "downloading":
      fill.style.width = `${(model.read / model.total) * 100}%`;
      setStatus(line, false, `${mb(model.read)} of ${mb(model.total)}`);
      break;
    case "failed":
      setStatus(line, false, model.message);
      break;
    default:
      fill.style.width = "0";
      setStatus(line, false, "Starting…");
  }
}

function renderHotkeys() {
  if (stopRecording) return;
  const rows = $("hotkey-rows");
  rows.replaceChildren();
  for (const [target, keys] of status.hotkeys) {
    const row = document.createElement("div");
    row.className = "row";
    const ok = heard.has(target);
    const state = document.createElement("span");
    state.className = "check";
    state.dataset.ok = String(ok);
    state.textContent = ok ? "✓" : "Press it now";
    const shown = kbd(pretty(keys));
    const change = document.createElement("button");
    change.textContent = "Change";
    change.onclick = () => rebind(target, shown, change);
    row.append(label(LABELS[target]), shown, state, change);
    rows.append(row);
  }
}

function rebind(target: Target, shown: HTMLElement, button: HTMLButtonElement) {
  stopRecording?.();
  clearTimeout(hotkeyTimer);
  button.textContent = "Cancel";
  button.onclick = () => finish(null);
  $("hotkey-note").textContent = "Press the new combination. Keys or a side mouse button both work. If nothing shows up, another app already uses it.";
  const finish = async (acc: string | null) => {
    stopRecording?.();
    stopRecording = undefined;
    if (acc) {
      try {
        const warning = await invoke<string | null>("set_hotkey", { target, accelerator: acc });
        $("hotkey-note").textContent = warning ?? "Now press the new combination to check it.";
        heard.delete(target);
        armHotkeyTimer();
      } catch (err) {
        $("hotkey-note").textContent = String(err);
      }
    } else {
      $("hotkey-note").textContent = "";
    }
    await refresh();
  };
  stopRecording = recordHotkey((keys) => (shown.textContent = keys), finish);
}

function armHotkeyTimer() {
  clearTimeout(hotkeyTimer);
  hotkeyTimer = window.setTimeout(() => {
    const missing = status.hotkeys.filter(([t]) => !heard.has(t)).map(([t]) => LABELS[t]);
    if (missing.length) {
      $("hotkey-note").textContent = `${missing.join(" and ")} didn't reach Zpeak. If you pressed it, another app probably uses it: choose Change.`;
    }
  }, HOTKEY_WAIT_MS);
}

/** The Skills' switches and the keyword model, for the Voice Phrases step. */
interface Skills {
  switches: Record<string, boolean>;
  keywords_installed: boolean;
  language_installed: boolean;
  language_size: number;
  local_tidy: boolean;
  downloading: { model: unknown; read: number; total: number }[];
}

type PhraseName = "start" | "stop" | "read";
const PHRASE_ROWS: [PhraseName, string][] = [
  ["start", "Starts Dictation"],
  ["stop", "Finishes it"],
  ["read", "Reads marked text"],
];
/** The user's phrases, and which of them Setup has heard. */
let phrases: Record<PhraseName, string> | undefined;
const heardPhrases = new Set<PhraseName>();

function renderPhraseRows() {
  if (!phrases) return;
  $("phrase-rows").replaceChildren(
    ...PHRASE_ROWS.map(([name, what]) => {
      const row = document.createElement("div");
      row.className = "row";
      const said = document.createElement("b");
      said.textContent = `"${phrases![name]}"`;
      const state = document.createElement("span");
      state.className = "check";
      state.dataset.ok = String(heardPhrases.has(name));
      state.textContent = heardPhrases.has(name) ? "✓ Heard" : "Say it";
      row.append(label(what), said, state);
      return row;
    }),
  );
  $<HTMLTextAreaElement>("phrases-box").placeholder =
    `Say "${phrases.start}", then a sentence, then "${phrases.stop}". Mark words here and say "${phrases.read}".`;
}

function renderPhrases(skills: Skills) {
  const box = $<HTMLInputElement>("phrases-on");
  const on = skills.switches.voice_phrases;
  box.checked = on;
  const download = skills.downloading.find((d) => d.model === "keywords");
  const line = $("phrases-line");
  if (download) setStatus(line, false, `Downloading… ${mb(download.read)} of ${mb(download.total)}`);
  else if (on && skills.keywords_installed) {
    setStatus(
      line,
      true,
      heardPhrases.size === PHRASE_ROWS.length ? "All Voice Phrases work." : "Listening. Say each phrase below.",
    );
  }
  else if (on) setStatus(line, false, "Couldn't download. Turn it off and on to try again.");
  else line.textContent = "";
  const listening = on && skills.keywords_installed && !download;
  const wasHidden = $("phrases-try").hidden;
  $("phrases-try").hidden = !listening;
  renderPhraseRows();
  // Dictation types into the focused field, so the words land in the practice box.
  if (listening && wasHidden) $("phrases-box").focus();
}

async function setPhrases(on: boolean) {
  const skills = await invoke<Skills>("skills_status");
  const next = await invoke<Skills>("set_skills", { skills: { ...skills.switches, voice_phrases: on } });
  if (on && !next.keywords_installed) invoke("skill_download", { model: "keywords" });
  renderPhrases(next);
}

interface Provider {
  kind: "ollama" | "anthropic" | "open_ai" | null;
  url: string;
  model: string;
  cleanup: boolean;
  answers: boolean;
  nearby_text: boolean;
}
let provider: Provider;
/** The tidy-model choice for Zpeak's own Language Model; no Ollama name starts with a colon. */
const OWN = ":own";
let skills: Skills;
let tidyError = "";

const online = (p: Provider) => p.kind === "anthropic" || p.kind === "open_ai";
const gb = (bytes: number) => `${(bytes / 1e9).toFixed(1)} GB`;
const languageDownload = () => skills.downloading.find((d) => d.model === "language");

/** The line under the model choice: the download while it runs, else what the choice means. */
function renderTidyNote() {
  const running = languageDownload();
  const value = $<HTMLSelectElement>("tidy-model").value;
  $("tidy-note").textContent = tidyError
    ? tidyError
    : value === OWN && running
      ? `Downloading: ${gb(running.read)} of ${gb(running.total)}. You can go on; choose Off to cancel.`
      : $<HTMLSelectElement>("tidy-model").disabled
        ? "Your online Model Provider does this; change it in Settings → Model Provider."
        : value === OWN || value === ""
          ? "Fixes false starts and misheard words on this Mac, in about a third of a second. Uses about 1.5 GB of memory."
          : "Runs in Ollama on this Mac and fixes false starts and misheard words; skipped if over 1.3 s.";
}

/** The writing step: what is on now, and the models Ollama has on this Mac. */
async function renderWriting() {
  const s = await invoke<{ screen_context: boolean; learn_words: boolean; provider: Provider }>("get_settings");
  provider = s.provider;
  $<HTMLInputElement>("screen-on").checked = s.screen_context;
  $<HTMLInputElement>("learn-on").checked = s.learn_words;
  skills = await invoke<Skills>("skills_status");
  const byProvider = provider.kind !== null && provider.cleanup;
  const pick = $<HTMLSelectElement>("tidy-model");
  const names = online(provider) ? [] : await invoke<string[]>("ollama_models", { url: provider.url }).catch(() => []);
  const chosen = byProvider ? provider.model : skills.local_tidy && skills.switches.language_model ? OWN : "";
  if (chosen && chosen !== OWN && !names.includes(chosen)) names.unshift(chosen);
  const download = skills.language_installed ? "" : ` (${gb(skills.language_size)} download)`;
  pick.replaceChildren(
    new Option("Off", ""),
    new Option(`Zpeak's own model${download}`, OWN),
    ...names.map((n) => new Option(online(provider) ? n : `Ollama: ${n}`, n)),
  );
  pick.value = chosen;
  // An online provider is set up, key and all, in Settings; Setup leaves it alone.
  pick.disabled = online(provider) && byProvider;
  tidyError = "";
  renderTidyNote();
  $("nearby-row").hidden = !byProvider;
  $("nearby-label").textContent = online(provider)
    ? "Also send the text around my cursor to the online provider"
    : "Also show it the text around my cursor (stays on this Mac)";
  $<HTMLInputElement>("nearby-on").checked = provider.nearby_text;
}

/** Permissions Setup has asked for by itself, so going Back doesn't ask again. */
const asked = new Set<"accessibility" | "microphone">();

// Steps start and stop what they need as they are entered and left.
async function enter(name: string | undefined) {
  clearInterval(poll);
  stopRecording?.();
  stopRecording = undefined;
  await invoke("hotkey_test", { on: name === "hotkeys" });
  await invoke("mic_test", { on: name === "microphone" && status.microphone === "granted" });
  // Ask by themselves when the step opens. The microphone alert is not awaited: the poll
  // below notices the answer, even if the user has moved on.
  if (name === "accessibility" && !status.accessibility && !asked.has(name)) {
    asked.add(name);
    invoke("prompt_accessibility");
  }
  if (name === "microphone" && status.microphone === "undetermined" && !asked.has(name)) {
    asked.add(name);
    invoke("request_microphone");
  }
  if (name === "accessibility" || name === "microphone") {
    // macOS has no permission-change event, so watch for the grant.
    poll = window.setInterval(async () => {
      const before = status;
      await refresh();
      if (sections[step].dataset.step !== name) return;
      const granted =
        name === "accessibility"
          ? !before.accessibility && status.accessibility
          : before.microphone !== "granted" && status.microphone === "granted";
      if (!granted) return;
      // Back from System Settings or the alert: Setup comes forward, ready for Continue.
      invoke("focus_setup");
      if (name === "microphone") await invoke("mic_test", { on: true });
    }, 1000);
  }
  if (name === "model") await invoke("download_model");
  if (name === "hotkeys") {
    $("hotkey-note").textContent = "";
    armHotkeyTimer();
  }
  if (name === "try") $("try-box").focus();
  if (name === "done") {
    $<HTMLInputElement>("updates-on").checked = (await invoke<{ check_updates: boolean }>("get_settings")).check_updates;
  }
  if (name === "writing") await renderWriting();
  if (name === "phrases") {
    phrases = (await invoke<{ phrases: Record<PhraseName, string> }>("get_settings")).phrases;
    renderPhrases(await invoke<Skills>("skills_status"));
  }
}

async function go(to: number) {
  step = Math.max(0, Math.min(sections.length - 1, to));
  await refresh();
  await enter(sections[step].dataset.step);
}

function label(text: string) {
  const el = document.createElement("span");
  el.textContent = text;
  return el;
}

function kbd(text: string) {
  const el = document.createElement("kbd");
  el.textContent = text;
  return el;
}

$("next").addEventListener("click", async () => {
  // WebKit slows the permission poll while Setup is hidden behind System Settings, so the
  // grant may not be seen yet when the user comes back and clicks: check now, not on the
  // next tick, so one click is enough.
  if (!canContinue()) {
    await refresh();
    if (!canContinue()) return;
  }
  if (sections[step].dataset.step === "done") return invoke("finish_setup");
  // Download in the background even if the user skipped past the model step.
  if (sections[step].dataset.step === "microphone") invoke("download_model");
  go(step + 1);
});
$("back").addEventListener("click", () => go(step - 1));
// Back in Setup from System Settings or the microphone alert: show the grant at once.
window.addEventListener("focus", () => status && refresh());
$("ax-open").addEventListener("click", () => invoke("request_accessibility"));
$("mic-allow").addEventListener("click", async () => {
  if (status.microphone === "denied") return invoke("open_microphone_settings");
  await invoke("request_microphone");
  await refresh();
  await enter("microphone");
});
$("model-retry").addEventListener("click", () => invoke("download_model"));
$<HTMLInputElement>("phrases-on").addEventListener("change", (e) => setPhrases((e.target as HTMLInputElement).checked));
listen<Skills>("skills-changed", ({ payload }) => {
  if (sections[step].dataset.step === "phrases") renderPhrases(payload);
  skills = payload;
  if (sections[step].dataset.step === "writing") renderTidyNote();
});
listen<[unknown, string]>("skill-download-error", ({ payload: [model, message] }) => {
  if (model !== "language" || sections[step].dataset.step !== "writing") return;
  tidyError = `Couldn't download it: ${message}. Try again in Settings → Dictation.`;
  renderTidyNote();
});
listen<PhraseName>("phrase-heard", async ({ payload }) => {
  heardPhrases.add(payload);
  if (sections[step].dataset.step === "phrases") renderPhrases(await invoke<Skills>("skills_status"));
});
$("try-sample").addEventListener("click", () => invoke("speak_sample"));
$<HTMLInputElement>("screen-on").addEventListener("change", (e) =>
  invoke("set_screen_context", { on: (e.target as HTMLInputElement).checked }),
);
$<HTMLInputElement>("learn-on").addEventListener("change", (e) =>
  invoke("set_learn_words", { on: (e.target as HTMLInputElement).checked }),
);
$<HTMLSelectElement>("tidy-model").addEventListener("change", async (e) => {
  const model = (e.target as HTMLSelectElement).value;
  // Off, or Zpeak's own model, keeps a provider that also answers Summarize and Explain.
  const next: Provider = model && model !== OWN
    ? { ...provider, kind: "ollama", model, cleanup: true }
    : { ...provider, kind: provider.answers || online(provider) ? provider.kind : null, cleanup: false, nearby_text: false };
  await invoke("set_provider", { provider: next });
  if (model !== OWN && skills.local_tidy && languageDownload()) await invoke("skill_cancel", { model: "language" });
  if (skills.local_tidy !== (model === OWN)) await invoke("set_local_tidy", { on: model === OWN });
  if (model === OWN && !skills.language_installed) await invoke("skill_download", { model: "language" });
  await renderWriting();
});
$<HTMLInputElement>("nearby-on").addEventListener("change", async (e) => {
  await invoke("set_provider", { provider: { ...provider, nearby_text: (e.target as HTMLInputElement).checked } });
  await renderWriting();
});
$<HTMLInputElement>("updates-on").addEventListener("change", (e) =>
  invoke("set_check_updates", { on: (e.target as HTMLInputElement).checked }),
);

listen<Model>("model-download", ({ payload }) => {
  if (!status) return;
  status.model = payload;
  if (sections[step].dataset.step === "model") renderModel(payload);
  else render();
});

listen<number>("setup-level", ({ payload }) => {
  const level = Math.min(1, Math.max(0, (20 * Math.log10(payload + 1e-6) + 55) / 45));
  $("mic-fill").style.width = `${(level * 100).toFixed(1)}%`;
});

// Turned off or on meanwhile: other Hotkeys work only while Zpeak is on.
listen("power", () => refresh());
listen<Target>("setup-hotkey", ({ payload }) => {
  heard.add(payload);
  if (status.hotkeys.every(([t]) => heard.has(t))) $("hotkey-note").textContent = "All Hotkeys work.";
  renderHotkeys();
});

// Switching microphone restarts the meter on the new one.
microphonePicker($<HTMLSelectElement>("mic-select"), () => invoke("mic_test", { on: status.microphone === "granted" }));

$("dots").replaceChildren(...sections.map(() => document.createElement("li")));
go(0);
