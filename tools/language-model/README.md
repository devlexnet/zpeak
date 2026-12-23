# Language Model spike (ADR 0007)

Code that produced the numbers in [ADR 0007](../../docs/adr/0007-language-model-runtime.md). Nothing here runs inside Zpeak. The mistral.rs half of the comparison, which ADR 0007 turned down, was removed on 2026-12-22: its pinned mistral.rs 0.8.1 needs a `zip` with known vulnerabilities, and newer releases don't run. It is in the git history: `git log -- tools/language-model/rust`.

```sh
mkdir -p ~/zpeak-spike-models && cd ~/zpeak-spike-models
hf download unsloth/Qwen3-4B-Instruct-2507-GGUF Qwen3-4B-Instruct-2507-Q4_K_M.gguf --local-dir .
hf download unsloth/Qwen3.5-4B-GGUF Qwen3.5-4B-Q4_K_M.gguf --local-dir .

# The trimmed prose each runtime is given: Quick Summarize's sentences, at most 60.
# From tools/language-model:
mkdir -p trimmed && for f in ../../docs/architecture.md ../../CONTRIBUTING.md; do
  cargo run -q --release --manifest-path ../../src-tauri/Cargo.toml --example summarize -- "$f" relevant > "trimmed/$(basename "$f").txt"
done

# llama.cpp, through llama-server (brew install llama.cpp); PROMPT=v1 for the first prompt
llama-server -m ~/zpeak-spike-models/Qwen3-4B-Instruct-2507-Q4_K_M.gguf --port 8091 -ngl 99 -c 8192 --jinja &
python3 llama.py 8091 trimmed/*.txt
```

Send one short request first, so the timings are with the model warm, as the app would keep it. The Wikipedia articles used for the long inputs (Aurora, Honey bee) are not committed; fetch their plain text from the MediaWiki API (`prop=extracts&explaintext=1`).
