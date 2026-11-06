# Releasing Zpeak

## Before the first public release

These are done once. Items marked **(owner)** need the repository owner, because they publish something or change repository settings.

- [ ] Decide the open "Decide:" items in [SPEC.md](SPEC.md#open-items), at least stable signing and the budget breaks.
- [ ] Fill in the contact address in [CODE_OF_CONDUCT.md](../CODE_OF_CONDUCT.md).
- [ ] Merge the feature branches into `main`.
- [ ] Generate the full dependency licence list (`cargo install cargo-about`, then `cargo about generate` with a template) and attach it to the release or add it to the repo.
- [ ] **(owner)** Make the repository public: Settings → General → Danger Zone → Change visibility.
- [ ] **(owner)** Add a description, the website and topics (macos, text-to-speech, dictation, speech-recognition, tauri, rust, on-device) under About on the repository page.
- [ ] **(owner)** Turn on Pages: Settings → Pages → Source: GitHub Actions. The Website workflow publishes `site/` to https://devlexnet.github.io/zpeak/.
- [ ] **(owner)** Turn on private vulnerability reporting: Settings → Security → Private vulnerability reporting, which [SECURITY.md](../SECURITY.md) relies on.
- [ ] **(owner)** Protect `main` so that CI must pass before merging.

## Every release

1. Update the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`.
2. Move the Unreleased notes in [CHANGELOG.md](../CHANGELOG.md) under the new version and date.
3. Build and test the DMG locally (`CI=true pnpm tauri build --bundles dmg`); install it in /Applications and run through Setup and both Hotkeys.
4. Update the screenshots in `site/images/` if the windows changed.
5. Commit, then tag: `git tag v0.1.0 && git push origin main v0.1.0`. **(owner)**
6. The Release workflow builds the DMG and creates a **draft** release. Check it, paste the changelog section into the notes, add the DMG's SHA-256 (`shasum -a 256 Zpeak_*.dmg`), and publish it. **(owner)**

Releases are unsigned until signing is decided, so the notes should repeat the README's "Open Anyway" step.
