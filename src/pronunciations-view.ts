// The Console's Pronunciations view: how Read Aloud says words and names.
import { invoke } from "@tauri-apps/api/core";
import { $, reload, settings, type Pronunciation } from "./settings-view";

interface Use {
  uses: number;
  last_at: number;
}

const word = () => $<HTMLInputElement>("say-word");
const sayAs = () => $<HTMLInputElement>("say-as");
const matchCase = () => $<HTMLInputElement>("say-case");
/** The entry being edited, replaced on save even if its word changed. */
let editing: string | null = null;

/** Saves the list; returns false and says why when an entry is refused. */
async function save(entries: Pronunciation[]): Promise<boolean> {
  const note = $("say-note");
  try {
    await invoke("set_pronunciations", { entries });
  } catch (err) {
    note.textContent = String(err);
    return false;
  }
  note.textContent = "";
  await reload();
  renderPronunciations();
  return true;
}

/** Plays a spelling; between slashes it is phonemes: "/ˈɔynəs/". */
async function hear(text: string) {
  const say = text.trim();
  if (!say) return;
  $("say-note").textContent = "";
  if (!/^\/.+\/$/.test(say)) return void invoke("preview", { text: say, voice: null });
  try {
    await invoke("preview_phonemes", { say });
  } catch (err) {
    $("say-note").textContent = String(err);
  }
}

function used(use: Use | undefined): string {
  if (!use) return "not used yet";
  const when = new Date(use.last_at).toLocaleDateString(undefined, { day: "numeric", month: "short" });
  return `used ${use.uses}× · ${when}`;
}

export async function renderPronunciations() {
  const uses = await invoke<Record<string, Use>>("pronunciation_uses");
  const list = $("say-list");
  if (!settings.pronunciations.length) {
    const box = document.createElement("div");
    box.className = "empty";
    box.textContent = 'No Pronunciations yet. Add a word and how it sounds, for example "Zpeak" as "speak", and press ▶ to hear it.';
    list.replaceChildren(box);
    return;
  }
  list.replaceChildren(
    ...settings.pronunciations.map((p) => {
      const row = document.createElement("div");
      row.className = "say-row";
      const cell = (text: string, cls = "") => Object.assign(document.createElement("span"), { textContent: text, className: cls });
      const btn = (text: string, label: string, onClick: () => void) => {
        const b = document.createElement("button");
        b.textContent = text;
        b.setAttribute("aria-label", label);
        b.addEventListener("click", onClick);
        return b;
      };
      row.append(
        cell(p.word + (p.match_case ? "  (match case)" : "")),
        cell(p.say, "says"),
        cell(used(uses[p.word]), "use"),
        btn("▶", `Hear ${p.word}`, () => hear(p.say)),
        btn("Edit", `Edit ${p.word}`, () => {
          editing = p.word;
          word().value = p.word;
          sayAs().value = p.say;
          matchCase().checked = p.match_case;
          $("say-save").textContent = "Save";
          sayAs().focus();
        }),
        btn("×", `Remove ${p.word}`, () => save(settings.pronunciations.filter((e) => e !== p))),
      );
      return row;
    }),
  );
}

export function initPronunciations() {
  $("say-try").addEventListener("click", () => hear(sayAs().value || word().value));
  $("say-form").addEventListener("submit", (e) => {
    e.preventDefault();
    const entry = { word: word().value.trim(), say: sayAs().value.trim(), match_case: matchCase().checked };
    if (!entry.word || !entry.say) return;
    // Saving the same word again replaces it.
    const others = settings.pronunciations.filter((p) => p.word !== entry.word && p.word !== editing);
    save([...others, entry]).then((saved) => {
      if (!saved) return;
      editing = null;
      word().value = sayAs().value = "";
      matchCase().checked = false;
      $("say-save").textContent = "Add";
    });
  });
}
