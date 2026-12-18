// The Console: Read Aloud and Dictation controls on the main panel, and the
// History, Pronunciations, Settings and Help views.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { pretty, type Target } from "./keys";
import { microphonePicker } from "./microphones";
import { initHistory, refreshHistory } from "./history-view";
import { initPronunciations, renderPronunciations } from "./pronunciations-view";
import { renderVoices } from "./voices-view";
import { initCommands, renderCommands } from "./commands-view";
import { initProvider, renderProvider, renderWhere } from "./provider-view";
import { initLanguages } from "./languages-view";
import { $, chooseVoice, fillVoices, initSettings, reload, settings, type VoiceInfo } from "./settings-view";
import { clearResult, initSkills, readAs } from "./skills-view";
import "./selection";

type Status = "ready" | "speaking" | "paused" | "listening" | "working";
type View = "panel" | "history" | "pronunciations" | "commands" | "voices" | "settings" | "help";

/** The readout at rest: Zpeak can be turned off (its Hotkey, the menu bar or the power key). */
const readout = () => (status === "ready" && settings && !settings.enabled ? "Off" : READOUT[status]);

const READOUT: Record<Status, string> = {
  ready: "Ready",
  speaking: "Reading aloud…",
  paused: "Paused",
  listening: "Recording…",
  working: "Working…",
};
const tape = $<HTMLTextAreaElement>("tape");

// ── Views ────────────────────────────────────────────────────────────────

function show(view: View) {
  for (const el of document.querySelectorAll<HTMLElement>(".view")) el.hidden = el.id !== `view-${view}`;
  for (const b of document.querySelectorAll<HTMLButtonElement>(".softkeys button")) {
    b.setAttribute("aria-current", String(b.dataset.view === view));
  }
  if (view === "history") refreshHistory();
  if (view === "pronunciations") renderPronunciations();
  if (view === "voices") renderVoices();
  if (view === "commands") renderCommands();
  if (view === "settings") renderProvider();
  if (view === "panel") tape.focus();
}

for (const b of document.querySelectorAll<HTMLButtonElement>(".softkeys button")) {
  b.addEventListener("click", () => {
    const view = b.dataset.view as View;
    show(b.getAttribute("aria-current") === "true" ? "panel" : view);
  });
}
for (const b of document.querySelectorAll(".view .close")) b.addEventListener("click", () => show("panel"));
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && document.querySelector(".view:not([hidden])")) show("panel");
});
listen<View>("console-view", ({ payload }) => show(payload));
document.addEventListener("click", (e) => {
  const goto = (e.target as HTMLElement).closest<HTMLElement>("[data-goto]")?.dataset.goto;
  if (goto) show(goto as View);
});

// ── Modes and transport ──────────────────────────────────────────────────

let status: Status = "ready";

const keyOf = (t: Target) => {
  const k = settings?.hotkeys.find(([target]) => target === t)?.[1];
  return k ? pretty(k) : "";
};

/** The text box's hint says what the current mode's keys do with it. */
function placeholder() {
  const read = keyOf("read_aloud");
  const dictate = keyOf("dictation");
  if (!settings.enabled) {
    const key = keyOf("power");
    tape.placeholder = `Zpeak is off: it doesn't listen, and its other Hotkeys do nothing. Turn it on with the power key above${key ? ` or ${key}` : ""}.`;
    return;
  }
  tape.placeholder =
    document.body.dataset.mode === "dictate"
      ? `Press Record and talk: your words are typed here. In any other app, ${dictate} dictates where the cursor is.`
      : `Type or paste text here, then press Play. In any other app, mark text and press ${read} to hear it.`;
}

function setMode(mode: "read" | "dictate") {
  document.body.dataset.mode = mode;
  placeholder();
  for (const b of document.querySelectorAll<HTMLButtonElement>(".mode")) {
    b.setAttribute("aria-checked", String(b.dataset.mode === mode));
  }
  for (const b of document.querySelectorAll<HTMLButtonElement>(".transport [data-for]")) {
    b.disabled = b.dataset.for !== mode || !settings.enabled;
  }
}
for (const b of document.querySelectorAll<HTMLButtonElement>(".mode")) {
  b.addEventListener("click", () => setMode(b.dataset.mode as "read" | "dictate"));
}

function flash(text: string) {
  $("readout-text").textContent = text;
  setTimeout(() => ($("readout-text").textContent = readout()), 1800);
}

$("play").addEventListener("click", () => {
  const marked = tape.value.slice(tape.selectionStart, tape.selectionEnd);
  const text = (marked || tape.value).trim();
  if (!text) return flash("Nothing to read");
  clearResult();
  invoke("play", { text, skill: readAs() });
});
$("pause").addEventListener("click", () => invoke("pause"));
$("stop").addEventListener("click", () => invoke(status === "listening" ? "toggle" : "stop"));
// Record must leave the text box focused, so the Dictation is typed into it.
const record = $("record");
record.addEventListener("mousedown", (e) => e.preventDefault());
record.addEventListener("click", () => {
  if (status !== "listening") tape.focus();
  invoke("toggle");
});
// Transcribe Again types into the text box too; the menu types it where the cursor is.
const again = $("transcribe-again");
again.addEventListener("mousedown", (e) => e.preventDefault());
again.addEventListener("click", () => {
  clearResult();
  tape.focus();
  invoke("transcribe_kept");
});

// ── Power ────────────────────────────────────────────────────────────────

const power = $("power");
power.addEventListener("click", () => invoke("set_enabled", { on: !settings.enabled }));
// Also when the Hotkey or the menu bar turned it off.
listen("power", () => reload());

function renderReadout() {
  $("readout-text").textContent = readout();
  $("status-text").textContent = readout();
}

function renderPower() {
  const on = settings.enabled;
  document.body.dataset.power = on ? "on" : "off";
  power.setAttribute("aria-checked", String(on));
  power.title = `${on ? "Turn Zpeak off: no microphone, no Hotkeys" : "Turn Zpeak on"}${keyOf("power") ? ` · ${keyOf("power")}` : ""}`;
  setMode((document.body.dataset.mode as "read" | "dictate") ?? "read");
  renderReadout();
}

// ── Status, clock and meters ─────────────────────────────────────────────

let clockStart = 0;
let clockHeld = 0;

listen<Status>("console-status", ({ payload }) => {
  const was = status;
  status = payload;
  document.body.dataset.status = status;
  renderReadout();
  if (status === "ready") clockHeld = clockStart = 0;
  else if (status === "paused") clockHeld += performance.now() - clockStart;
  else if (was === "ready" || was === "paused") clockStart = performance.now();
  if (status === "ready") renderClock();
});

function renderClock() {
  const running = status === "speaking" || status === "listening" || status === "working";
  const ms = clockHeld + (running && clockStart ? performance.now() - clockStart : 0);
  const s = Math.floor(ms / 1000);
  const pad = (n: number) => String(n).padStart(2, "0");
  $("clock").textContent = `${pad(Math.floor(s / 3600))}:${pad(Math.floor(s / 60) % 60)}:${pad(s % 60)}`;
}
setInterval(renderClock, 250);

function cells(meter: HTMLElement, n: number) {
  meter.replaceChildren(...Array.from({ length: n }, () => document.createElement("i")));
  return [...meter.children] as HTMLElement[];
}
const levelCells = cells($("level"), 30);
const volumeCells = cells($("volume-meter"), 10);

function light(list: HTMLElement[], fraction: number, hot = 0.75, peak = 0.93) {
  const lit = Math.round(fraction * list.length);
  list.forEach((c, i) => {
    c.classList.toggle("on", i < lit);
    c.classList.toggle("hot", i / list.length >= hot);
    c.classList.toggle("peak", i / list.length >= peak);
  });
}

// The waveform scrolls right to left, one bar per level reading.
const wave = $<HTMLCanvasElement>("wave");
const ctx = wave.getContext("2d")!;
const BAR = 4;
let bars: number[] = [];
let lastLevel = 0;

function sizeWave() {
  const ratio = devicePixelRatio || 1;
  wave.width = wave.clientWidth * ratio;
  wave.height = wave.clientHeight * ratio;
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  // Keep the newest bars across a resize.
  const n = Math.ceil(wave.clientWidth / BAR);
  bars = [...new Array(Math.max(0, n - bars.length)).fill(0), ...bars.slice(-n)];
  drawWave();
}

function drawWave() {
  const w = wave.clientWidth;
  const h = wave.clientHeight;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#b4dc8c";
  ctx.shadowColor = "rgba(180, 220, 140, 0.6)";
  ctx.shadowBlur = 4;
  bars.forEach((v, i) => {
    const x = i * BAR;
    // Silence draws as the dotted line of an idle trace.
    const height = Math.max(1.5, v * (h - 4));
    if (v < 0.02 && i % 2) return;
    ctx.fillRect(x, (h - height) / 2, 2, height);
  });
}

/** RMS → 0…1 on a rough loudness curve. */
const loud = (rms: number) => Math.min(1, Math.sqrt(rms) * 2.4);

listen<number>("console-level", ({ payload }) => {
  const v = loud(payload);
  lastLevel = performance.now();
  bars.push(v);
  bars.shift();
  light(levelCells, v);
  drawWave();
});
// Fall back to silence when the levels stop coming.
setInterval(() => {
  if (performance.now() - lastLevel > 120 && bars.some((b) => b > 0)) {
    bars.push(0);
    bars.shift();
    light(levelCells, 0);
    drawWave();
  }
}, 60);
addEventListener("resize", sizeWave);

// ── Volume knob ──────────────────────────────────────────────────────────

const knob = $("knob");
let volume = 1;
let saveTimer: number | undefined;

function setVolume(v: number, save = true) {
  volume = Math.min(1.5, Math.max(0, Math.round(v * 100) / 100));
  knob.style.setProperty("--turn", `${-135 + (volume / 1.5) * 270}deg`);
  knob.setAttribute("aria-valuenow", String(Math.round(volume * 100)));
  knob.title = `Volume ${Math.round(volume * 100)}%`;
  light(volumeCells, volume / 1.5, 0.67, 0.9);
  if (save) {
    clearTimeout(saveTimer);
    saveTimer = window.setTimeout(() => invoke("set_volume", { volume }), 60);
  }
}

knob.addEventListener("pointerdown", (e) => {
  knob.setPointerCapture(e.pointerId);
  const startY = e.clientY;
  const start = volume;
  const move = (m: PointerEvent) => setVolume(start + (startY - m.clientY) / 150);
  const up = () => {
    knob.removeEventListener("pointermove", move);
    knob.removeEventListener("pointerup", up);
  };
  knob.addEventListener("pointermove", move);
  knob.addEventListener("pointerup", up);
});
knob.addEventListener("wheel", (e) => {
  e.preventDefault();
  setVolume(volume - e.deltaY / 500);
});
knob.addEventListener("keydown", (e) => {
  const step = { ArrowUp: 0.05, ArrowRight: 0.05, ArrowDown: -0.05, ArrowLeft: -0.05 }[e.key];
  if (step) {
    e.preventDefault();
    setVolume(volume + step);
  }
});

// ── Hotkey hints, Help and start-up ──────────────────────────────────────

function hotkeyHints() {
  placeholder();
  const hints: [string, string][] = [
    ["play", `Play the text box · Read Aloud anywhere: ${keyOf("read_aloud")}`],
    ["record", `Record into the text box · Dictation anywhere: ${keyOf("dictation")}`],
  ];
  for (const [id, hint] of hints) $(id).title = hint;
  for (const b of document.querySelectorAll<HTMLButtonElement>(".mode")) {
    b.title = b.dataset.mode === "read" ? `Read Aloud · ${keyOf("read_aloud")}` : `Dictation · ${keyOf("dictation")}`;
  }
  for (const k of document.querySelectorAll<HTMLElement>("kbd[data-key]")) k.textContent = keyOf(k.dataset.key as Target);
}

interface About {
  version: string;
  paths: [string, string][];
}

async function initHelp() {
  const nav = $("help-nav");
  nav.addEventListener("click", (e) => {
    const page = (e.target as HTMLElement).dataset.page;
    if (!page) return;
    for (const b of nav.querySelectorAll<HTMLElement>("button")) b.setAttribute("aria-current", String(b.dataset.page === page));
    for (const a of document.querySelectorAll<HTMLElement>(".help-pages article")) a.hidden = a.dataset.page !== page;
  });
  for (const b of document.querySelectorAll<HTMLButtonElement>("[data-reveal]")) {
    b.addEventListener("click", () => invoke("reveal_path", { key: b.dataset.reveal }));
  }
  const about = await invoke<About>("about");
  $("version").textContent = about.version;
  for (const [key, path] of about.paths) {
    const el = document.querySelector<HTMLElement>(`code[data-path="${key}"]`);
    if (el) el.textContent = path;
  }
}

async function start() {
  const voices = await invoke<VoiceInfo[]>("voices");
  initSettings(voices);
  initHistory();
  initPronunciations();
  initCommands();
  initProvider();
  initLanguages();
  document.addEventListener("settings-changed", renderWhere);
  initSkills();
  initHelp();

  const voice = $<HTMLSelectElement>("voice");
  voice.addEventListener("change", () => chooseVoice(voice.value));
  const sample = (select: HTMLSelectElement) => () =>
    invoke("preview", { text: "Hi, I'm Zpeak. Mark text in any app and I'll read it to you.", voice: select.value });
  $("voice-sample").addEventListener("click", sample(voice));
  $("voice-all-sample").addEventListener("click", sample($<HTMLSelectElement>("voice-all")));
  document.addEventListener("settings-changed", () => {
    fillVoices(voice, voices, false);
    hotkeyHints();
    renderPower();
  });
  microphonePicker($<HTMLSelectElement>("mic"));

  const s = await reload();
  setVolume(s.volume, false);
  setMode("read");
  sizeWave();
  show((location.hash.slice(1) as View) || "panel");
}

start();
