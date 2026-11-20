## What and why

<!-- What changes for the user, and why. Link the issue: "Fixes #123". -->

## How it was tested

<!-- Unit tests, a built app in /Applications, a measurement… -->

## Checks

- [ ] `pnpm build`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test --lib` pass
- [ ] New dependencies are permissively licensed (`cargo deny check` in `src-tauri/`)
- [ ] CHANGELOG's Unreleased section says what changed for users, if anything did
- [ ] GLOSSARY, SPEC, ADRs and Help (`console.html`) updated if this changes what they describe
- [ ] Tested in a built app in /Applications, if it touches Hotkeys, Selection, typing or permissions
