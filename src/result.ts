// The Result Panel: an answer shown as text next to the cursor.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

const $ = (id: string) => document.getElementById(id)!;
let shown = "";

listen<[string, string]>("result-show", ({ payload: [label, text] }) => {
  shown = text;
  $("label").textContent = label;
  $("text").textContent = text;
  $("copy").textContent = "Copy";
  $("panel").hidden = false;
  $("text").scrollTop = 0;
});

const close = () => invoke("result_hide");
$("close").addEventListener("click", close);
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") close();
});
$("copy").addEventListener("click", async () => {
  await invoke("result_copy", { text: shown });
  $("copy").textContent = "Copied";
});
