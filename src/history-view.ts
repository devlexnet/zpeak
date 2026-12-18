// The Console's History view: searchable, paged Dictations.
import { invoke } from "@tauri-apps/api/core";
import { pretty } from "./keys";
import { $, reload, settings } from "./settings-view";

type Change =
  | { kind: "filler"; word: string }
  | { kind: "repeat"; word: string }
  | { kind: "vocabulary"; heard: string; wrote: string }
  | { kind: "translated"; from: string; to: string; said: string }
  | { kind: "model"; before: string }
  | { kind: "corrected"; dropped: string };

interface Entry {
  id: number;
  at: number;
  app: string;
  text: string;
  speech_ms: number;
  process_ms: number;
  changes: Change[];
}

const list = () => $("history-list");
let search = "";
let lastId: number | null = null;
let lastDay = "";
let done = false;
let loading = false;

const day = (ms: number) =>
  new Date(ms).toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
const time = (ms: number) => new Date(ms).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });

/** "um ×2", "github → GitHub", "the said twice". */
function describe(changes: Change[]): string[] {
  const fillers = new Map<string, number>();
  const out: string[] = [];
  for (const c of changes) {
    if (c.kind === "filler") fillers.set(c.word, (fillers.get(c.word) ?? 0) + 1);
    else if (c.kind === "repeat") out.push(`"${c.word}" said twice`);
    else if (c.kind === "translated") out.push(`translated ${c.from} → ${c.to} from "${c.said}"`);
    else if (c.kind === "model") out.push(`Model Provider tidied "${c.before}"`);
    else if (c.kind === "corrected") out.push(`took back "${c.dropped}"`);
    else out.push(`${c.heard} → ${c.wrote}`);
  }
  const dropped = [...fillers].map(([w, n]) => (n > 1 ? `${w} ×${n}` : w));
  return dropped.length ? [`dropped ${dropped.join(", ")}`, ...out] : out;
}

function button(text: string, label: string, onClick: () => void) {
  const b = document.createElement("button");
  b.textContent = text;
  b.setAttribute("aria-label", label);
  b.addEventListener("click", onClick);
  return b;
}

function render(entry: Entry) {
  const d = day(entry.at);
  if (d !== lastDay) {
    const h = document.createElement("div");
    h.className = "day";
    h.textContent = d;
    list().append(h);
    lastDay = d;
  }
  const el = document.createElement("article");
  el.className = "entry";
  const meta = document.createElement("div");
  meta.className = "entry-meta";
  const facts = [time(entry.at), entry.app || "Unknown app", `${(entry.speech_ms / 1000).toFixed(1)} s spoken`, `typed in ${entry.process_ms} ms`];
  meta.append(...facts.map((f) => Object.assign(document.createElement("span"), { textContent: f })));
  const actions = document.createElement("span");
  actions.className = "actions";
  actions.append(
    button("Copy", "Copy this Dictation", () => invoke("copy_text", { text: entry.text })),
    button("▶", "Read this Dictation aloud", () => invoke("preview", { text: entry.text, voice: null })),
    button("Delete", "Delete this Dictation", async () => {
      await invoke("history_delete", { id: entry.id });
      el.remove();
    }),
  );
  meta.append(actions);
  const text = document.createElement("p");
  text.className = "entry-text";
  text.textContent = entry.text;
  el.append(meta, text);
  const changes = describe(entry.changes);
  if (changes.length) {
    const ul = document.createElement("ul");
    ul.className = "changes";
    ul.setAttribute("aria-label", "What Cleanup changed");
    ul.append(...changes.map((c) => Object.assign(document.createElement("li"), { textContent: c })));
    el.append(ul);
  }
  list().append(el);
}

function empty(text: string, action?: [string, () => void]) {
  const box = document.createElement("div");
  box.className = "empty";
  box.append(Object.assign(document.createElement("p"), { textContent: text }));
  if (action) box.append(button(action[0], action[0], action[1]));
  list().replaceChildren(box);
}

async function more() {
  if (loading || done) return;
  loading = true;
  const page = await invoke<Entry[]>("history_page", { search, before: lastId });
  loading = false;
  if (lastId === null && page.length === 0) {
    const key = settings.hotkeys.find(([t]) => t === "dictation")?.[1];
    if (search) empty(`No Dictations match "${search}".`);
    else if (!settings.history) empty("History is off, so Dictations aren't kept.", ["Turn on History", turnOn]);
    else empty(`No Dictations yet. Dictate in any app${key ? ` with ${pretty(key)}` : ""} and it shows up here.`);
    done = true;
    return;
  }
  page.forEach(render);
  if (page.length) lastId = page[page.length - 1].id;
  done = page.length < 50;
}

async function turnOn() {
  await invoke("set_history", { on: true, delete: false });
  await reload();
  refreshHistory();
}

export function refreshHistory() {
  list().replaceChildren();
  lastId = null;
  lastDay = "";
  done = false;
  more();
}

export function initHistory() {
  let timer: number | undefined;
  $<HTMLInputElement>("history-search").addEventListener("input", (e) => {
    clearTimeout(timer);
    timer = window.setTimeout(() => {
      search = (e.target as HTMLInputElement).value.trim();
      refreshHistory();
    }, 200);
  });
  list().addEventListener("scroll", () => {
    const l = list();
    if (l.scrollTop + l.clientHeight > l.scrollHeight - 200) more();
  });
  const exportButton = $<HTMLButtonElement>("history-export");
  exportButton.addEventListener("click", async () => {
    try {
      await invoke("history_export");
      exportButton.textContent = "Saved to Downloads";
    } catch (err) {
      exportButton.textContent = "Export failed";
      console.error(err);
    }
    setTimeout(() => (exportButton.textContent = "Export"), 2500);
  });
  // Clearing everything takes a second click.
  const clear = $<HTMLButtonElement>("history-clear");
  let armed = false;
  clear.addEventListener("click", async () => {
    if (!armed) {
      armed = true;
      clear.textContent = "Click again to clear";
      setTimeout(() => {
        armed = false;
        clear.textContent = "Clear all";
      }, 3000);
      return;
    }
    armed = false;
    clear.textContent = "Clear all";
    await invoke("history_clear");
    refreshHistory();
  });
}
