# Language Model spike (ADR 0007)

Code that produced the numbers in [ADR 0007](../../docs/adr/0007-language-model-runtime.md). Nothing here runs inside Zpeak.

```sh
mkdir -p ~/zpeak-spike-models && cd ~/zpeak-spike-models
hf download unsloth/Qwen3-4B-Instruct-2507-GGUF Qwen3-4B-Instruct-2507-Q4_K_M.gguf --local-dir .
hf download unsloth/Qwen3.5-4B-GGUF Qwen3.5-4B-Q4_K_M.gguf --local-dir .

# The trimmed prose each runtime is given: Quick Summarize's sentences, at most 60.
# From tools/language-model:
mkdir -p trimmed && for f in ../../docs/architecture.md ../../CONTRIBUTING.md; do
  cargo run -q --release --manifest-path ../../src-tauri/Cargo.toml --example summarize -- "$f" relevant > "trimmed/$(basename "$f").txt"
done

# mistral.rs, in process (first prompt only; it trims the files itself)
(cd rust && MISTRALRS_METAL_PRECOMPILE=0 cargo run --release -- ~/zpeak-spike-models Qwen3-4B-Instruct-2507-Q4_K_M.gguf ../../../docs/architecture.md)

# llama.cpp, through llama-server (brew install llama.cpp); PROMPT=v1 for the first prompt
llama-server -m ~/zpeak-spike-models/Qwen3-4B-Instruct-2507-Q4_K_M.gguf --port 8091 -ngl 99 -c 8192 --jinja &
python3 llama.py 8091 trimmed/*.txt
```

Send one short request first, so the timings are with the model warm, as the app would keep it. The Wikipedia articles used for the long inputs (Aurora, Honey bee) are not committed; fetch their plain text from the MediaWiki API (`prop=extracts&explaintext=1`).
