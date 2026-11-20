# Contributing to Zpeak

Thanks for helping. Zpeak is small and opinionated, so please open an issue before a large change, so we can agree on the approach first.

## Before you start

- Read [GLOSSARY.md](GLOSSARY.md). Code, UI text and docs use its terms (Selection, Hotkey, Voice, Vocabulary, Pronunciation…), and it lists the words to avoid.
- Product rules are in [docs/SPEC.md](docs/SPEC.md); architectural decisions in [docs/adr/](docs/adr/). A change that goes against one of them needs that document updated in the same pull request, with the reason.
- [docs/architecture.md](docs/architecture.md) shows how the parts fit together.

## Setup

See [Build from source](README.md#build-from-source). `scripts/fetch-runtime.sh` downloads sherpa-onnx's libraries into `src-tauri/vendor/` and `scripts/fetch-models.sh` the models into `src-tauri/models/`; neither is committed.

## Checks

Pull requests must pass, and CI runs:

```sh
pnpm build                                   # TypeScript type check and Vite build
cd src-tauri
cargo fmt --check                            # rustfmt, max width 120
cargo clippy --all-targets -- -D warnings
cargo test --lib
cargo deny check                             # licences, advisories, sources (cargo install cargo-deny)
```

CI also lints the workflows with [actionlint](https://github.com/rhysd/actionlint), runs `pnpm audit`, and, once the repository is public, CodeQL. Dependabot opens grouped dependency updates weekly; a few crates are held back on purpose (see `.github/dependabot.yml`).

## Conventions

- **Rust core, thin pages.** Anything fast, system-level or stateful belongs in `src-tauri/src`; the pages in `src/` show state and call commands.
- **Speed is a feature.** Keep to the budgets in [ADR 0003](docs/adr/0003-performance-budget.md) and log a timing line (`log::info!`) for anything on a Hotkey path.
- **Privacy.** Never log, store or send Selection, Dictation or Pronunciation text, except in History, which the user turns on.
- **Licences.** Dependencies and models must be permissively licensed (MIT, Apache 2.0, BSD, CC-BY and similar). No GPL; this is why espeak-ng isn't used. `src-tauri/deny.toml` lists the licences allowed for Rust crates, and CI checks every pull request against it.
- **Tests** for logic that can be tested without the OS: text rewriting, Cleanup, storage, parsing.
- **Help stays true.** If a change affects what users see, update the Console's Help pages (`console.html`) in the same pull request.
- Write UI text in plain, active sentences. Errors say what happened and what to do.

## Accessibility and macOS permissions

Selection capture, typing and the mouse-button tap need Accessibility, which macOS grants per app and path. When testing a built app, install it in `/Applications`; under `pnpm tauri dev` the permission belongs to your terminal.

## Code of conduct

Everyone taking part agrees to the [Code of Conduct](CODE_OF_CONDUCT.md).
