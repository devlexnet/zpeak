# Laya as the Decision Model, run from Rust

Status: proposed (2026-11-07), pending the spike in SPEC → Open items → Skills, slice 1.

An Instruction ("Zpeak open Safari") has to become one Skill, one operation and one target, on the user's Mac and fast enough to feel instant. Zpeak only needs a choice among known options here, not generated text, so we use a decision model rather than a language model: **Laya** by Convai Innovations (Apache 2.0), a ModernBERT-large encoder with heads that pick one option, give a score, or answer yes/no in a single forward pass. We export it to ONNX and run it through the ONNX Runtime Zpeak already links for sherpa-onnx, so no new runtime or server is shipped. The model downloads when Command is first turned on (about 0.5 GB at int8, to be confirmed).

The choice is made in steps that Laya answers one at a time: which Skill, which operation, then which target from a list Zpeak builds itself (installed apps, the user's Shortcuts, languages). Free text such as a search query or the text to translate is cut from the Instruction by rules, not by the model.

Untrained, Laya is weak (about 36 % on a public routing test; a tuned checkpoint reached about 77 %), so it is fine-tuned on a few hundred generated Instructions. It is adopted only if the spike shows, on the user's Mac, at least about 95 % right at confidence 0.9 or above on clear Instructions and a decision in well under 100 ms. Otherwise rules handle open, search, run and translate while the training is improved.

## Considered Options

- **Strands Decider** (Apache 2.0): about 95 % right at confidence 0.9 or above without training, but 1.9B parameters, a 5 GB download, Python and MLX only, and LoRA training needs an NVIDIA GPU. It would mean shipping a Python server beside a Rust app.
- **A small instruct language model** (e.g. Qwen2.5 1.5B) choosing tools by generating JSON: handles any phrasing and can extract arguments, but decodes token by token (about 0.3–1 s), gives no calibrated confidence and can produce invalid output. Zpeak uses one for Summarize and Explain, not for decisions.
- **Rules and fuzzy matching only**: instant and needs no model, but only understands fixed phrasings. Kept as the fallback.
- **Model Provider** (Cloud or Ollama): breaks "nothing leaves your Mac" for Cloud and requires setup for Ollama. Left for later.
