"""Clean the generated set and merge it with gen.py's training rows.

    python merge.py llm.jsonl train.jsonl > train4.jsonl

Drops slot Instructions whose target the hint can't see (the writer model sometimes names an app
outside the pools), anything also in a test set, and duplicates.
"""
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).parent
TESTS = ["hand.jsonl", "real.jsonl", "fresh.jsonl", "holdout.jsonl"]
NEEDS_HINT = {"open_app": "installed app", "run_shortcut": "Shortcuts"}


def bare(text):
    return text.split(" (")[0].strip().lower().rstrip(".!?")


tests = {bare(json.loads(l)["text"]) for t in TESTS for l in open(HERE / t)}
tests |= {bare(json.loads(l)["text"]) for l in open(sys.argv[3])} if len(sys.argv) > 3 else set()
seen, dropped = set(), {"no hint": 0, "in a test set": 0, "duplicate": 0}
for path in sys.argv[1:3]:
    for line in open(path):
        row = json.loads(line)
        key = bare(row["text"])
        need = NEEDS_HINT.get(row["operation"])
        if need and need not in row["text"]:
            dropped["no hint"] += 1
        elif key in tests:
            dropped["in a test set"] += 1
        elif key in seen:
            dropped["duplicate"] += 1
        else:
            seen.add(key)
            print(json.dumps(row))
print(f"kept {len(seen)}, dropped {dropped}", file=sys.stderr)
