// The Console's Voices view: every Voice by language, each with a sample, and the English ones
// to choose from. All come with Zpeak in the one Kokoro model; nothing is downloaded.
import { invoke } from "@tauri-apps/api/core";
import { $, chooseVoice, settings, type VoiceInfo } from "./settings-view";

interface Group {
  language: string;
  note: string;
  sample: string;
  choosable: boolean;
  voices: VoiceInfo[];
}

let groups: Group[] | null = null;

export async function renderVoices() {
  groups ??= await invoke<Group[]>("voice_catalog");
  const list = $("voice-list");
  list.replaceChildren(
    ...groups.flatMap((g) => {
      const head = document.createElement("div");
      head.className = "voice-group";
      head.append(
        Object.assign(document.createElement("h3"), { textContent: g.language }),
        Object.assign(document.createElement("p"), { className: "muted", textContent: g.note }),
      );
      const rows = g.voices.map((v) => {
        const row = document.createElement("div");
        row.className = "voice-row";
        const current = v.name === settings.voice;
        row.toggleAttribute("data-current", current);
        const hear = document.createElement("button");
        hear.textContent = "▶";
        hear.setAttribute("aria-label", `Hear ${v.label}`);
        hear.addEventListener("click", () => invoke("preview", { text: g.sample, voice: v.name }));
        const use = document.createElement("button");
        if (g.choosable) {
          use.textContent = current ? "In use" : "Use";
          use.disabled = current;
          use.addEventListener("click", async () => {
            await chooseVoice(v.name);
            renderVoices();
          });
        } else {
          use.hidden = true;
        }
        // The group already says the language: "Female 1".
        const label = v.label.replace(/^.*?(Female|Male)/, "$1");
        row.append(Object.assign(document.createElement("span"), { textContent: label }), hear, use);
        return row;
      });
      return [head, ...rows];
    }),
  );
}
