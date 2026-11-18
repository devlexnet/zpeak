# Decision Model training (ADR 0006)

Scripts that produced the numbers in [ADR 0006](../../docs/adr/0006-laya-decision-model.md). Run them in a scratch folder with a Python 3.12 virtual environment; nothing here runs inside Zpeak.

```sh
uv venv --python 3.12 .venv && VIRTUAL_ENV=$PWD/.venv uv pip install "laya[onnx]" onnx onnxscript
python gen.py                       # train, check and test sets plus schema.json
python -c "import json,gen; [open(d,'w').write(''.join(json.dumps(dict(json.loads(l),text=gen.hint(json.loads(l)['text'])))+'\n' for l in open(s))) for s,d in [('hand.jsonl','hand.hinted.jsonl')]]"
python to_rows.py train.jsonl train.laya.jsonl check.jsonl check.laya.jsonl
python -c "from huggingface_hub import snapshot_download as d; d('convaiinnovations/laya', allow_patterns=['multilingual/*'], local_dir='ckpt-ml')"
USE_TF=0 laya-train --data train.laya.jsonl --eval check.laya.jsonl --base ./ckpt-ml/multilingual \
  --out ./tuned-ml --epochs 6 --micro-batch 8 --grad-accum 2 --shuffle-options --device mps --seed 1
python evaluate.py ./tuned-ml       # Python accuracy and timing
python export_onnx.py ./tuned-ml --out onnx/ml   # laya-rust/tools/export_onnx.py from the Laya repo
```

Then time it from Rust with the crate in `rust/` (see the header of `rust/src/main.rs`). It lives outside Zpeak's crate so ordinary builds never fetch laya-onnx. The test set uses phrasings that never appear in training, and `hand.jsonl` is written by hand, so the scores measure how well the model handles new wording.

The shipped model (slice 2) is trained on more varied data and scored on a held-out set:

```sh
python fresh.py answerdotai/ModernBERT-base fresh-base       # a new Laya head on ModernBERT-base
python gen_llm.py > llm.jsonl                                 # needs Ollama with qwen3.5:27b (Apache 2.0)
python merge.py llm.jsonl train.jsonl test.jsonl > train4.jsonl
python to_rows.py train4.jsonl train4.laya.jsonl check.jsonl check.laya.jsonl
USE_TF=0 laya-train --data train4.laya.jsonl --eval check.laya.jsonl --base ./fresh-base \
  --out ./tuned-base4 --epochs 12 --micro-batch 8 --grad-accum 2 --shuffle-options --device mps --seed 1
python evaluate.py ./tuned-base4 test hand.hinted real.hinted fresh.hinted holdout.hinted
```

`holdout.jsonl` is the held-out set: written before any slice 2 data or result was seen, never edited, and never shown to a generator. ADR 0006's target (no false actions at confidence 0.9 or above) is measured on it. `real.jsonl` and `fresh.jsonl` shaped the negative examples, so they are regression sets now. `cargo run --release --example plan -- "open Safari"` (in `src-tauri`) shows what the app would ask on this Mac.

`fresh.py <encoder> <dir>` builds a new Laya checkpoint on any encoder (ModernBERT-base in ADR 0006) for `laya-train --base <dir>`. 

`gen.hint` adds what Zpeak knows at runtime: which names in the Instruction are installed apps or the user's Shortcuts.
