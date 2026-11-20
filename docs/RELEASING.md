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
- [ ] **(owner)** Turn on Dependabot alerts and security updates: Settings → Advanced Security. Version updates (`.github/dependabot.yml`) run without this.
- [ ] **(owner)** Protect `main`: Settings → Rules → Rulesets → New branch ruleset for the default branch, with "Require a pull request before merging" and "Require status checks to pass": `check` and `lint workflows` (CI), and `cargo-deny` and `pnpm audit` (Dependencies). CodeQL's `analyze (…)` checks can be added once it runs.
- [ ] **(owner)** Once public, check that the CodeQL workflow ran, and that Settings → Advanced Security shows no duplicate "default setup" (the workflow replaces it).

## Every release

1. Update the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`.
2. Move the Unreleased notes in [CHANGELOG.md](../CHANGELOG.md) under the new version and date.
3. Build and test the DMG locally (`CI=true pnpm tauri build --bundles dmg`); install it in /Applications and run through Setup and both Hotkeys.
4. Update the screenshots in `site/images/` if the windows changed.
5. Optional: run the Release workflow by hand (Actions → Release → Run workflow) on `main`. It builds the DMG without releasing it and keeps it as a workflow artifact, to check the CI build before tagging.
6. Commit, then tag: `git tag v0.1.0 && git push origin main v0.1.0`. **(owner)**
7. The Release workflow checks that the tag matches the app's version, builds the DMG and creates a **draft** release with the version's CHANGELOG section, the "Open Anyway" step, the DMG and its `.sha256`, and, while the repository is public, a build attestation. Check the draft and publish it. **(owner)**

Releases are unsigned until signing is decided; the notes repeat the README's "Open Anyway" step for that reason.
