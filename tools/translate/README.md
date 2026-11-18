# Translate models

Zpeak hosts Firefox's translation models itself (ADR 0008): Mozilla's CDN is provisioned for Firefox, not for other apps.

`package.py` builds one archive per language, `zpeak-translate-<lang>-v1.tar.bz2`, holding both directions as `translate-<lang>/{en-<lang>,<lang>-en}/{model.bin,vocab.spm}` plus `SOURCE.json`. It takes the newest released models from Mozilla's Remote Settings, checks each file against its record's SHA-256, and prints each archive's size and SHA-256 for `src-tauri/src/translate.rs`. The archives are reproducible: the same models give the same bytes.

```sh
python3 -I tools/translate/package.py /tmp/translate-release
gh release create translate-models-v1 /tmp/translate-release/*.tar.bz2 --repo devlexnet/zpeak-models --title "Translate models v1" --notes "Firefox translation models (MPL-2.0), English with es/fr/it/pt; see SOURCE.json in each archive."
```

When Mozilla releases newer models, package them as `-v2`, upload them to a new release and update the four archives' URL, size and SHA-256 in `translate.rs`.
