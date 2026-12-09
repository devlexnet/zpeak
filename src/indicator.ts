// Listening Indicator: bars follow the voice level from the Rust core.
import { listen } from "@tauri-apps/api/event";

type Show =
  | { state: "listening" }
  | { state: "working" }
  | { state: "hint"; text: string }
  | { state: "ask"; options: string[] };

const BARS = 9;
// Centre bars move most, like a voice envelope.
const SHAPE = Array.from({ length: BARS }, (_, i) => 0.45 + 0.55 * Math.sin(((i + 0.5) / BARS) * Math.PI));

const pill = document.getElementById("pill")!;
const hint = document.getElementById("hint")!;
const ask = document.getElementById("ask")!;
const live = document.getElementById("live")!;
/** How much of what Dictation has heard fits in the panel (three lines); the newest words show. */
const LIVE_CHARS = 160;
const barsEl = pill.querySelector(".bars")!;
const bars = SHAPE.map((_, i) => {
  const bar = document.createElement("span");
  bar.style.setProperty("--i", String(i));
  barsEl.appendChild(bar);
  return bar;
});

let target = 0;
let level = 0;
const heights = new Array(BARS).fill(0.18);

listen<Show>("indicator", ({ payload }) => {
  pill.dataset.state = payload.state;
  hint.textContent = payload.state === "hint" ? payload.text : "";
  ask.replaceChildren(...(payload.state === "ask" ? question(payload.options) : []));
  if (payload.state !== "listening") target = 0;
  live.textContent = "";
  for (const bar of bars) bar.style.transform = "";
});

/// One choice reads "Open Safari?" with Return and Esc; several are numbered 1–3.
function question(options: string[]): HTMLElement[] {
  const keyed = (key: string, label: string) => {
    const span = document.createElement("span");
    const cap = document.createElement("kbd");
    cap.textContent = key;
    const text = document.createElement("span");
    text.className = "label";
    text.textContent = label;
    span.append(cap, text);
    return span;
  };
  const row = (...parts: HTMLElement[]) => {
    const li = document.createElement("li");
    li.append(...parts);
    return li;
  };
  if (options.length === 1) {
    const title = document.createElement("li");
    title.className = "title";
    title.textContent = `${options[0]}?`;
    const keys = document.createElement("li");
    keys.className = "keys";
    keys.append(keyed("return", "Do it"), keyed("esc", "Cancel"));
    return [title, keys];
  }
  const rows = options.map((option, i) => row(keyed(String(i + 1), option)));
  const cancel = document.createElement("li");
  cancel.className = "keys";
  cancel.append(keyed("esc", "Cancel"));
  return [...rows, cancel];
}

listen<string>("indicator-place", ({ payload }) => {
  document.body.dataset.place = payload;
});

listen<string>("indicator-text", ({ payload }) => {
  if (pill.dataset.state !== "listening") return;
  live.textContent = lastSentences(payload.trim());
});

/** The last two sentences of `text` (the one being spoken counts), cut at the start to fit. */
function lastSentences(text: string): string {
  const sentences = text.match(/[^.!?]+(?:[.!?]+["')\]]*|$)\s*/g) ?? [text];
  let shown = sentences.slice(-2).join("").trim();
  if (shown.length > LIVE_CHARS) shown = shown.slice(-LIVE_CHARS).replace(/^\S*\s/, "");
  return shown.length < text.length ? `…${shown}` : shown;
}

listen<number>("indicator-level", ({ payload }) => {
  // Speech RMS sits around 0.01–0.2; map it onto a perceptual 0–1 range.
  target = Math.min(1, Math.max(0, (20 * Math.log10(payload + 1e-6) + 50) / 38));
});

function frame(t: number) {
  if (pill.dataset.state === "listening") {
    // Fast attack, slower release, so the bars feel alive without jitter.
    level += (target - level) * (target > level ? 0.5 : 0.12);
    bars.forEach((bar, i) => {
      const wobble = 0.85 + 0.15 * Math.sin(t / 90 + i * 1.7);
      // A slow, low wave runs across the bars even in silence, so the
      // indicator reads as sound waves rather than stubs; the voice rides on top.
      const idle = 0.2 + 0.14 * (0.5 + 0.5 * Math.sin(t / 260 - i * 0.7));
      const goal = idle + (0.95 - idle) * level * SHAPE[i] * wobble;
      heights[i] += (goal - heights[i]) * 0.35;
      bar.style.transform = `scaleY(${heights[i].toFixed(3)})`;
    });
  }
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
