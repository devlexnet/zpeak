// The Console's Commands view: the user's own Commands ("Zpeak, standup").
import { invoke } from "@tauri-apps/api/core";
import { $, reload, settings, type CommandKind, type OwnCommand } from "./settings-view";

const PLACEHOLDER: Record<CommandKind, string> = {
  link: "meet.google.com/abc-defg-hij",
  app: "App name, e.g. Notes",
  file: "~/Documents/Plan.pdf",
  shortcut: "Shortcut name",
  type: "",
};
const VERB: Record<CommandKind, string> = {
  link: "opens",
  app: "opens",
  file: "opens",
  shortcut: "runs",
  type: "types",
};

const phrase = () => $<HTMLInputElement>("cmd-phrase");
const kind = () => $<HTMLSelectElement>("cmd-kind");
const target = () => $<HTMLInputElement>("cmd-target");
const text = () => $<HTMLTextAreaElement>("cmd-text");
const ask = () => $<HTMLInputElement>("cmd-ask");
/** The phrase being edited, replaced on save even if it changed. */
let editing: string | null = null;

function showKind() {
  const typing = kind().value === "type";
  target().hidden = typing;
  text().hidden = !typing;
  target().placeholder = PLACEHOLDER[kind().value as CommandKind];
}

async function save(commands: OwnCommand[]): Promise<boolean> {
  const note = $("cmd-note");
  try {
    await invoke("set_own_commands", { commands });
  } catch (err) {
    note.textContent = String(err);
    return false;
  }
  note.textContent = "";
  await reload();
  renderCommands();
  return true;
}

function describe(c: OwnCommand): string {
  const what = c.does.kind === "type" ? `“${c.does.target.replace(/\s+/g, " ")}”` : c.does.target.replace(/^https:\/\//, "");
  return `${VERB[c.does.kind]} ${what}`;
}

export function renderCommands() {
  const list = $("cmd-list");
  const commands = settings.commands ?? [];
  if (!commands.length) {
    const box = document.createElement("div");
    box.className = "empty";
    box.textContent =
      'No Commands of your own yet. Give a phrase something to do, for example "standup" opens your meeting link, then say "Zpeak, standup" while dictating.';
    list.replaceChildren(box);
    return;
  }
  list.replaceChildren(
    ...commands.map((c) => {
      const row = document.createElement("div");
      row.className = "cmd-row";
      const cell = (t: string, cls = "") => Object.assign(document.createElement("span"), { textContent: t, className: cls, title: t });
      const btn = (t: string, label: string, onClick: () => void) => {
        const b = document.createElement("button");
        b.textContent = t;
        b.setAttribute("aria-label", label);
        b.addEventListener("click", onClick);
        return b;
      };
      row.append(
        cell(`“${c.phrase}”`),
        cell(describe(c), "does"),
        cell(c.ask ? "asks first" : "runs at once", "ask"),
        btn("Edit", `Edit ${c.phrase}`, () => {
          editing = c.phrase;
          phrase().value = c.phrase;
          kind().value = c.does.kind;
          showKind();
          (c.does.kind === "type" ? text() : target()).value = c.does.target;
          ask().checked = c.ask;
          $("cmd-save").textContent = "Save";
          phrase().focus();
        }),
        btn("×", `Remove ${c.phrase}`, () => save(commands.filter((e) => e !== c))),
      );
      return row;
    }),
  );
}

export function initCommands() {
  kind().addEventListener("change", showKind);
  showKind();
  $("cmd-form").addEventListener("submit", (e) => {
    e.preventDefault();
    const k = kind().value as CommandKind;
    const entry: OwnCommand = {
      phrase: phrase().value.trim(),
      does: { kind: k, target: k === "type" ? text().value : target().value.trim() },
      ask: ask().checked,
    };
    if (!entry.phrase || !entry.does.target.trim()) {
      $("cmd-note").textContent = "Give it a phrase and something to do.";
      return;
    }
    const others = (settings.commands ?? []).filter((c) => c.phrase !== entry.phrase && c.phrase !== editing);
    save([...others, entry]).then((saved) => {
      if (!saved) return;
      editing = null;
      phrase().value = target().value = text().value = "";
      ask().checked = true;
      $("cmd-save").textContent = "Add";
    });
  });
}
