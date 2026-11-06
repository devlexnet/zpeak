// Microphone choice, shared by Settings and Setup.
import { invoke } from "@tauri-apps/api/core";

interface Microphones {
  chosen: string | null;
  current: string | null;
  names: string[];
}

/** Fills `select` with "Automatic" and every microphone, then saves changes and calls `changed`. */
export async function microphonePicker(select: HTMLSelectElement, changed: () => void = () => {}) {
  const fill = async () => {
    const mics = await invoke<Microphones>("microphones");
    const auto = new Option(mics.chosen === null && mics.current ? `Automatic (${mics.current})` : "Automatic", "");
    const names = [...mics.names];
    // Keep a chosen microphone listed while it is unplugged.
    if (mics.chosen !== null && !names.includes(mics.chosen)) names.push(mics.chosen);
    select.replaceChildren(auto, ...names.map((n) => new Option(n, n)));
    select.value = mics.chosen ?? "";
  };
  select.addEventListener("focus", fill);
  select.addEventListener("change", async () => {
    await invoke("set_microphone", { name: select.value || null });
    await fill();
    changed();
  });
  await fill();
}
