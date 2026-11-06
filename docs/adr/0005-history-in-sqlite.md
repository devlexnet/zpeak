# History in SQLite with full-text search

Status: accepted (2026-11-06).

History must be searchable, page through months of Dictations without loading them into memory, and delete single entries or everything past the retention. We store it in one SQLite file (`history.sqlite` in the app data folder) through `rusqlite` with its bundled SQLite (public domain, MIT bindings, about 1.5 MB), and search it with an FTS5 index using the `unicode61` tokenizer with accents removed. The view pages by keyset (`WHERE id < ? ORDER BY id DESC LIMIT 50`), so each page costs the same however long History grows. Pronunciation usage counts live in the same file, so Read Aloud never rewrites the settings file.

FTS5 folds accents but not separate letters: "ø" does not match "o", so "Øines" is found by "øines", not "oines".

## Considered Options

- **Append-only JSONL**: simplest and human-readable, but search scans the whole file and every delete or prune rewrites it.
- **JSON in the settings file**: already there, but the settings are rewritten whole on every change and would grow without bound.
