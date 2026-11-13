#!/usr/bin/env python3
"""Package Firefox's translation models for Zpeak's own release (ADR 0008).

For each language, takes the newest released English→language and language→English models
from Mozilla's Remote Settings, checks each file's SHA-256 against its record, and writes
zpeak-translate-<lang>-v1.tar.bz2 holding translate-<lang>/{en-<lang>,<lang>-en}/{model.bin,
vocab.spm} plus SOURCE.json (record ids, versions, hashes). Prints each archive's size and
SHA-256 for src-tauri/src/translate.rs.

Run: python3 -I tools/translate/package.py <out dir> [es fr it pt]
"""
import hashlib, io, json, re, subprocess, sys, tarfile
from pathlib import Path

RECORDS = "https://firefox.settings.services.mozilla.com/v1/buckets/main/collections/translations-models/records"
CDN = "https://firefox-settings-attachments.cdn.mozilla.net/"


def get(url):
    # curl uses the system's certificates; python.org builds of Python ship none.
    return subprocess.run(["curl", "-fsSL", "-A", "zpeak-model-packager", url],
                          check=True, capture_output=True).stdout


def version_key(v):
    return tuple(int(x) for x in v.split("."))


def newest(records, src, trg):
    """The newest released (numeric-only version) records for one direction, by file type."""
    pair = [r for r in records if (r["fromLang"], r["toLang"]) == (src, trg)
            and re.fullmatch(r"\d+(\.\d+)*", r["version"]) and not r.get("filter_expression")]
    if not pair:
        sys.exit(f"no released model for {src}-{trg}")
    top = max(version_key(r["version"]) for r in pair)
    files = {r["fileType"]: r for r in pair if version_key(r["version"]) == top}
    if "vocab" not in files:
        sys.exit(f"{src}-{trg}: separate source and target vocabularies are not supported yet")
    return files


def add(tar, name, data):
    info = tarfile.TarInfo(name)
    info.size = len(data)
    info.mode = 0o644
    info.mtime = 0
    tar.addfile(info, io.BytesIO(data))


def main():
    out = Path(sys.argv[1])
    langs = sys.argv[2:] or ["es", "fr", "it", "pt"]
    out.mkdir(parents=True, exist_ok=True)
    records = json.loads(get(RECORDS))["data"]
    for lang in langs:
        root = f"translate-{lang}"
        archive = out / f"zpeak-translate-{lang}-v1.tar.bz2"
        source = []
        with tarfile.open(archive, "w:bz2") as tar:
            for src, trg in (("en", lang), (lang, "en")):
                files = newest(records, src, trg)
                for kind, name in (("model", "model.bin"), ("vocab", "vocab.spm")):
                    r = files[kind]
                    data = get(CDN + r["attachment"]["location"])
                    digest = hashlib.sha256(data).hexdigest()
                    if digest != r["attachment"]["hash"]:
                        sys.exit(f"{src}-{trg} {kind}: hash mismatch")
                    add(tar, f"{root}/{src}-{trg}/{name}", data)
                    source.append({"pair": f"{src}-{trg}", "file": name, "name": r["name"],
                                   "id": r["id"], "version": r["version"], "sha256": digest})
            add(tar, f"{root}/SOURCE.json", json.dumps(source, indent=2).encode())
        data = archive.read_bytes()
        print(f"{lang}: {archive.name} {len(data)} bytes sha256 {hashlib.sha256(data).hexdigest()}"
              f" (versions {sorted({s['version'] for s in source})})")


main()
