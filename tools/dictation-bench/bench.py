# /// script
# requires-python = ">=3.12"
# dependencies = ["jiwer==4.0.0", "whisper-normalizer==1.1.1"]
# ///
"""Dictation benchmark: Zpeak against Apple's on-device speech recognition on the same recordings.

    uv run bench.py fetch en_us              # the FLEURS test set, pinned and checked (290 MB)
    uv run bench.py run en_us --limit 100    # every system on the same 100 clips
    uv run bench.py score en_us              # word error rate and speed, as results/en_us/report.md
    uv run bench.py live en_us --system "Wispr Flow" --hotkey ctrl+alt+w --mode hold --limit 25
                                             # a real app, through a virtual microphone

See README.md for the method. Nothing here is part of Zpeak.
"""

import argparse
import csv
import hashlib
import json
import os
import platform
import random
import statistics
import subprocess
import sys
import tarfile
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
DATA = HERE / "data"
RESULTS = HERE / "results"
BUILD = HERE / ".build"
REPO = HERE.parent.parent

# FLEURS (Conneau et al. 2022, CC BY 4.0) at a fixed commit, with the SHA-256 of each file.
FLEURS_COMMIT = "70bb2e84b976b7e960aa89f1c648e09c59f894dd"
FLEURS = {
    "en_us": {
        "test.tsv": "74c046239374deeb60fa63f258f907388093a32bcaa3140965f70ef05c79f7ca",
        "test.tar.gz": "d9c2e37b41aacd41bc283554a0a82b5476b36887049774ecb2819dcaaa55a356",
        "locale": "en-US",
        "whisper": "en",
    },
    "nb_no": {
        "test.tsv": "d137ed2b39d3294ee72423b08352ff6184123bd25477050b8e0b953aab8e29d4",
        "test.tar.gz": "96fa705a6b30bc24548855f8dd1a2d722feb6bc78b9dfb2750dc075dc83a1ff4",
        "locale": "nb-NO",
        "whisper": "no",
    },
}
ZPEAK_MODELS = Path.home() / "Library/Application Support/net.devlex.zpeak/models"


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def fetch(lang: str) -> None:
    folder = DATA / lang
    folder.mkdir(parents=True, exist_ok=True)
    for name in ("test.tsv", "test.tar.gz"):
        path = folder / name
        if not path.exists() or sha256(path) != FLEURS[lang][name]:
            url = f"https://huggingface.co/datasets/google/fleurs/resolve/{FLEURS_COMMIT}/data/{lang}/" + (
                name if name.endswith(".tsv") else f"audio/{name}"
            )
            print(f"Downloading {url}")
            urllib.request.urlretrieve(url, path)
        if sha256(path) != FLEURS[lang][name]:
            path.unlink()
            sys.exit(f"{name} doesn't match its pinned SHA-256; deleted it.")
    clips = folder / "clips"
    clips.mkdir(exist_ok=True)
    with tarfile.open(folder / "test.tar.gz") as tar:
        for member in tar:
            if member.isfile() and member.name.endswith(".wav"):
                member.name = Path(member.name).name
                tar.extract(member, clips, filter="data")
    print(f"{len(list(clips.glob('*.wav')))} clips in {clips}")


def subset(lang: str, limit: int) -> list[dict]:
    """One recording per sentence, the first by file name, for the first `limit` sentences by id:
    the same clips for every system and every run."""
    rows = {}
    with (DATA / lang / "test.tsv").open(newline="") as f:
        for sentence, file, raw, *_ in csv.reader(f, delimiter="\t", quoting=csv.QUOTE_NONE):
            if sentence not in rows or file < rows[sentence]["file"]:
                rows[sentence] = {"id": Path(file).stem, "file": file, "reference": raw}
    chosen = [rows[s] for s in sorted(rows, key=int)][:limit]
    clips = DATA / lang / "clips"
    missing = [r["file"] for r in chosen if not (clips / r["file"]).exists()]
    if missing:
        sys.exit(f"Missing clips; run: uv run bench.py fetch {lang}")
    for r in chosen:
        r["path"] = str(clips / r["file"])
    return chosen


def build() -> dict[str, Path]:
    BUILD.mkdir(exist_ok=True)
    apple = BUILD / "apple-speech"
    if not apple.exists() or apple.stat().st_mtime < (HERE / "apple/main.swift").stat().st_mtime:
        subprocess.run(
            ["xcrun", "swiftc", "-O", "apple/main.swift", "-o", apple, "-Xlinker", "-sectcreate", "-Xlinker",
             "__TEXT", "-Xlinker", "__info_plist", "-Xlinker", "apple/Info.plist"],
            cwd=HERE, check=True,
        )
    live = BUILD / "dictation-live"
    if not live.exists() or live.stat().st_mtime < (HERE / "live/main.swift").stat().st_mtime:
        subprocess.run(["xcrun", "swiftc", "-O", "live/main.swift", "-o", live], cwd=HERE, check=True)
    target = REPO / "src-tauri/target/bench"
    subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=HERE / "zpeak", check=True,
                   env={**os.environ, "CARGO_TARGET_DIR": str(target)})
    return {"apple": apple, "live": live, "zpeak": target / "release/zpeak-bench"}


def systems(lang: str, tools: dict[str, Path], models: Path) -> dict[str, list]:
    whisper = FLEURS[lang]["whisper"]
    found = {}

    def where(model: str) -> Path | None:
        """Zpeak's models folder, or data/models for a model downloaded for the benchmark only."""
        return next((m for m in (models, DATA / "models") if (m / model).exists()), None)

    # Parakeet doesn't know Norwegian: Zpeak uses Whisper for it.
    if lang == "en_us" and (folder := where("sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8")):
        found["zpeak-parakeet"] = [tools["zpeak"], folder, "parakeet"]
    if folder := where("sherpa-onnx-whisper-turbo"):
        found["zpeak-whisper"] = [tools["zpeak"], folder, f"whisper:{whisper}"]
    found["apple-transcriber"] = [tools["apple"], "transcriber", FLEURS[lang]["locale"]]
    found["apple-recognizer"] = [tools["apple"], "recognizer", FLEURS[lang]["locale"]]
    return found


def run(lang: str, limit: int, only: list[str] | None, models: Path) -> None:
    clips = subset(lang, limit)
    out = RESULTS / lang
    out.mkdir(parents=True, exist_ok=True)
    (out / "clips.json").write_text(json.dumps([{k: r[k] for k in ("id", "reference")} for r in clips], indent=1))
    for name, command in systems(lang, build(), models).items():
        if only and name not in only:
            continue
        print(f"{name}: {len(clips)} clips", flush=True)
        # One process per system: models load once, and no system runs while another does.
        done = subprocess.run([*map(str, command), *(r["path"] for r in clips)], capture_output=True, text=True)
        if done.returncode:
            print(f"  skipped: {done.stderr.strip().splitlines()[-1] if done.stderr.strip() else done.returncode}")
            continue
        (out / f"{name}.jsonl").write_text(done.stdout)


def live(lang: str, limit: int, system: str, hotkey: str, mode: str, device: str) -> None:
    clips = subset(lang, limit)
    out = RESULTS / lang
    out.mkdir(parents=True, exist_ok=True)
    known = out / "clips.json"
    if known.exists() and [c["id"] for c in json.loads(known.read_text())][:limit] != [r["id"] for r in clips]:
        sys.exit("results/ holds a different set of clips; move it away first.")
    if not known.exists():
        known.write_text(json.dumps([{k: r[k] for k in ("id", "reference")} for r in clips], indent=1))
    slug = "live-" + "".join(c if c.isalnum() else "-" for c in system.lower())
    tool = build()["live"]
    print(f"{system}: {len(clips)} clips, about {sum(1 for _ in clips) * 16 // 60 + 1} minutes. "
          "Leave the keyboard and mouse alone until it ends.", flush=True)
    with (out / f"{slug}.jsonl").open("w") as f:
        subprocess.run([str(tool), system, hotkey, mode, device, *(r["path"] for r in clips)], stdout=f, check=True)


def percentile(values: list[float], p: float) -> float:
    values = sorted(values)
    return values[min(len(values) - 1, round(p / 100 * (len(values) - 1)))]


def interval(errors: list[int], words: list[int], base: list[int] | None) -> tuple[float, float, float, float]:
    """95 % bootstrap intervals over clips (1,000 resamples, fixed seed): for the word error rate,
    and for its difference from `base`'s on the same resampled clips."""
    rng = random.Random(0)
    n, wer, diff = len(errors), [], []
    for _ in range(1000):
        pick = [rng.randrange(n) for _ in range(n)]
        total = sum(words[i] for i in pick)
        wer.append(100 * sum(errors[i] for i in pick) / total)
        if base:
            diff.append(100 * (sum(errors[i] for i in pick) - sum(base[i] for i in pick)) / total)
    lo, hi = percentile(wer, 2.5), percentile(wer, 97.5)
    return (lo, hi, percentile(diff, 2.5), percentile(diff, 97.5)) if base else (lo, hi, 0.0, 0.0)


def score(lang: str) -> None:
    import jiwer
    from whisper_normalizer.basic import BasicTextNormalizer
    from whisper_normalizer.english import EnglishTextNormalizer

    normalize = EnglishTextNormalizer() if lang.startswith("en") else BasicTextNormalizer()
    out = RESULTS / lang
    references = {c["id"]: c["reference"] for c in json.loads((out / "clips.json").read_text())}
    def against(r: dict) -> str:
        return f"{r['dlo']:+.1f} to {r['dhi']:+.1f}" if r["vs"] else "—"

    rows, live_rows, per_clip = [], [], {}
    for path in sorted(out.glob("*.jsonl")):
        lines = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
        for system in dict.fromkeys(line["system"] for line in lines):
            got = {line["id"]: line for line in lines if line["system"] == system}
            ids = [i for i in references if i in got]
            refs = [normalize(references[i]) for i in ids]
            hyps = [normalize(got[i]["hypothesis"]) for i in ids]
            measures = jiwer.process_words(refs, hyps)
            clip = [jiwer.process_words(r, h) for r, h in zip(refs, hyps)]
            per_clip[system] = (ids, [m.substitutions + m.deletions + m.insertions for m in clip],
                                [len(r.split()) for r in refs])
            if path.name.startswith("live-"):
                waits = [got[i]["after_end_ms"] for i in ids if "after_end_ms" in got[i]]
                live_rows.append({
                    "system": system, "clips": len(ids), "wer": measures.wer * 100,
                    "empty": sum(1 for h in hyps if not h.strip()),
                    "p50": percentile(waits, 50) if waits else 0, "p95": percentile(waits, 95) if waits else 0,
                })
                continue
            ms = [got[i]["decode_ms"] for i in ids]
            audio = sum(got[i]["audio_s"] for i in ids)
            rows.append({
                "system": system, "clips": len(ids), "wer": measures.wer * 100,
                "sub": measures.substitutions, "del": measures.deletions, "ins": measures.insertions,
                "speed": audio / (sum(ms) / 1000), "p50": percentile(ms, 50), "p95": percentile(ms, 95),
                "empty": sum(1 for h in hyps if not h.strip()),
            })
    rows.sort(key=lambda r: r["wer"])
    # Each system against Zpeak as it types: with Parakeet, or Whisper where Parakeet doesn't run.
    base = next((s for s in per_clip if "Parakeet + Cleanup" in s), next((s for s in per_clip if "+ Cleanup" in s), None))
    for r in rows + live_rows:
        ids, errors, words = per_clip[r["system"]]
        theirs = None
        if base and r["system"] != base:
            b = dict(zip(per_clip[base][0], per_clip[base][1]))
            if all(i in b for i in ids):
                theirs = [b[i] for i in ids]
        r["lo"], r["hi"], r["dlo"], r["dhi"] = interval(errors, words, theirs)
        r["vs"] = theirs is not None
    live_rows.sort(key=lambda r: r["wer"])
    chip = subprocess.run(["sysctl", "-n", "machdep.cpu.brand_string"], capture_output=True, text=True).stdout.strip()
    memory = int(subprocess.run(["sysctl", "-n", "hw.memsize"], capture_output=True, text=True).stdout) // 2**30
    commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=REPO, capture_output=True, text=True).stdout.strip()
    lines = [
        f"# Dictation benchmark: FLEURS {lang} test",
        "",
        f"| System | Word error rate (95 % interval) | Against {base or '—'} | Substitutions / deletions / insertions | Empty | Speed (× real time) | Per clip, median / 95th percentile |",
        "|---|---:|---:|---:|---:|---:|---:|",
        *(f"| {r['system']} | {r['wer']:.1f} % ({r['lo']:.1f}–{r['hi']:.1f}) | {against(r)} | {r['sub']} / {r['del']} / {r['ins']} | {r['empty']} | "
          f"{r['speed']:.0f}× | {r['p50']:.0f} / {r['p95']:.0f} ms |" for r in rows),
        "",
        f"{rows[0]['clips'] if rows else 0} clips, one per sentence, the same for every system. Lower word error rate is better. "
        f"Text is normalized with Whisper's {'English' if lang.startswith('en') else 'basic'} normalizer (whisper-normalizer 1.1.1) "
        "before scoring with jiwer 4.0.0, so punctuation and capitals don't count. Speed is seconds of audio per second of "
        "work, each file decoded whole after loading and warming the model; Zpeak decodes while you talk, so in use it waits "
        "only for the last phrase.",
        *([
            "",
            "## Live, through each app",
            "",
            f"| App | Word error rate (95 % interval) | Against {base or '—'} | Empty | Wait after you stop, median / 95th percentile |",
            "|---|---:|---:|---:|---:|",
            *(f"| {r['system']} | {r['wer']:.1f} % ({r['lo']:.1f}–{r['hi']:.1f}, {r['clips']} clips) | {against(r)} | {r['empty']} | {r['p50']:.0f} / {r['p95']:.0f} ms |"
              for r in live_rows),
            "",
            "Each clip played into a virtual microphone (BlackHole) while the app's Hotkey was pressed; the wait is from the "
            "end of the clip until the app's text stopped changing in the benchmark's window, checked every 20 ms. "
            "Apps that rewrite or reformat what you said on purpose score a higher word error rate for it.",
        ] if live_rows else []),
        "",
        "The interval is a 95 % bootstrap over the clips (1,000 resamples). \"Against\" is the 95 % interval of the "
        "difference in word error rate from that Zpeak row on the same clips, in percentage points: when it includes 0, "
        "these clips don't show a difference. File mode decodes each clip whole, while Zpeak decodes phrase by phrase as "
        "you talk, so its accuracy in use can differ a little too; live mode measures that. Every system decodes one clip "
        "unscored first, to load its model. SFSpeechRecognizer starts over after a pause in longer clips and then reports "
        "only the last stretch; the runner keeps the earlier text (apple/main.swift). SpeechTranscriber has no Norwegian.",
        "",
        f"{chip}, {memory} GB, macOS {platform.mac_ver()[0]}. Zpeak {commit}. FLEURS at {FLEURS_COMMIT[:12]}.",
    ]
    (out / "report.md").write_text("\n".join(lines) + "\n")
    print("\n".join(lines))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    for name in ("fetch", "run", "score", "live"):
        p = sub.add_parser(name)
        p.add_argument("lang", choices=sorted(FLEURS))
        if name == "run":
            p.add_argument("--limit", type=int, default=100, help="clips, one per sentence (default 100)")
            p.add_argument("--only", help="comma-separated systems, e.g. zpeak-parakeet,apple-transcriber")
            p.add_argument("--models", type=Path, default=ZPEAK_MODELS, help="Zpeak's models folder")
        if name == "live":
            p.add_argument("--system", required=True, help='the app\'s name for the report, e.g. "Wispr Flow"')
            p.add_argument("--hotkey", required=True, help="its Hotkey: ctrl+alt+s, fn, rightcmd, …")
            p.add_argument("--mode", choices=["hold", "toggle"], required=True, help="hold it, or press to start and stop")
            p.add_argument("--limit", type=int, default=25, help="clips (default 25, about 7 minutes)")
            p.add_argument("--device", default="BlackHole 2ch", help="the virtual microphone")
    args = parser.parse_args()
    if args.command == "fetch":
        fetch(args.lang)
    elif args.command == "live":
        live(args.lang, args.limit, args.system, args.hotkey, args.mode, args.device)
    elif args.command == "run":
        run(args.lang, args.limit, args.only.split(",") if args.only else None, args.models)
    else:
        score(args.lang)


if __name__ == "__main__":
    main()
