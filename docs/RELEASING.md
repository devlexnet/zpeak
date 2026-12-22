# Releasing Zpeak

## Before the first public release

These are done once. After making the repository public, `scripts/after-public.sh` does the release environment (and moves the secrets into it), the `main` ruleset, private vulnerability reporting and Pages in one go; the About box, Dependabot and release immutability were set on 2026-12-22. Items marked **(owner)** need the repository owner, because they publish something or change repository settings.

- [ ] Decide the open "Decide:" items in [SPEC.md](SPEC.md#open-items), at least the budget breaks.
- [ ] **(owner)** Make the updater's signing key: run `scripts/updater-key.sh`. It makes the key pair, writes the public key into `src-tauri/tauri.conf.json`, stores the private key and its password as the `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` secrets, and asks you to back them up. Commit the config change. Without it the Release workflow refuses to draft a release, since whoever installed it could never update from inside Zpeak.
- [ ] **(owner)** Put the signing keys behind your approval: Settings → Environments → New environment `release` → Required reviewers: yourself (and untick "Allow administrators to bypass" if you want it to hold for you too). Then add the five signing secrets to the environment (`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_API_KEY_P8`, `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: `gh secret set NAME --env release`; the Apple values from where you keep them, the updater's from `scripts/updater-key.sh`) and delete them from the repository's secrets. Every Release run then waits for your Approve, and nobody who can push a workflow can read the keys without it. The variables (`APPLE_SIGNING_IDENTITY` and the rest) aren't secret and can stay.
- [ ] **(owner)** Make the repository public: Settings → General → Danger Zone → Change visibility.
- [ ] **(owner)** Add a description, the website and topics (macos, text-to-speech, dictation, speech-recognition, tauri, rust, on-device) under About on the repository page.
- [ ] **(owner)** Upload a social preview image (Settings → General → Social preview); `site/images/console-read.png` fits.
- [ ] **(owner)** Turn on Pages: Settings → Pages → Source: GitHub Actions. The Website workflow then publishes https://devlexnet.github.io/zpeak/ when the site changes or a release is published. Run it once by hand (Actions → Website → Run workflow) after turning Pages on.
- [ ] **(owner)** Turn on release immutability: Settings → General → Releases. A published release's files and tag can then never be changed, by anyone; a mistake is fixed with a new version.
- [ ] **(owner)** Turn on private vulnerability reporting: Settings → Security → Private vulnerability reporting, which [SECURITY.md](../SECURITY.md) relies on.
- [ ] **(owner)** Turn on Dependabot alerts and security updates: Settings → Advanced Security. Version updates (`.github/dependabot.yml`) run without this.
- [ ] **(owner)** Protect `main`: Settings → Rules → Rulesets → New branch ruleset for the default branch, with "Require a pull request before merging" and "Require status checks to pass": `check` and `lint workflows` (CI), and `cargo-deny` and `pnpm audit` (Dependencies). CodeQL's `analyze (…)` checks can be added once it runs.
- [ ] **(owner)** Once public, check that the CodeQL workflow ran, and that Settings → Advanced Security shows no duplicate "default setup" (the workflow replaces it).

## Every release

1. Update the screenshots in `site/images/` if the windows changed.
2. On a branch, run `node scripts/release.mjs 0.2.0`. It puts the version in `package.json`, `Cargo.toml`, `Cargo.lock` and `tauri.conf.json`, and moves the Unreleased notes in [CHANGELOG.md](../CHANGELOG.md) under it with today's date. These notes are what users read, on the release and on the website.
3. Optional: run the Release workflow by hand on that branch (Actions → Release → Run workflow). It builds the same signed DMG without a release and keeps it as a workflow artifact, to test before merging.
4. Merge the branch into `main`. **(owner)** The Release workflow sees a dated version without a release, and creates a **draft** with the notes, the signed and notarized DMG, its `.sha256`, the signed update archive and `latest.json` (with the updater key), the crate licences (`THIRD_PARTY_LICENSES.md`), and, while the repository is public, a build attestation. Other merges build nothing.
5. Install the draft's DMG and run through Setup and both Hotkeys.
6. Publish the draft. **(owner)** This makes the tag `v0.2.0`, makes it the version installed copies update to, and starts the Website workflow, which points the Download button at the new DMG and adds the version to the [Releases page](https://devlexnet.github.io/zpeak/releases.html).

If the draft isn't right, delete it, merge the fix, and run the Release workflow by hand on `main` with "Create the draft release" ticked. Don't push tags yourself: publishing makes them.

Installed copies see a release only once it is published (they read `releases/latest/download/latest.json`), so a draft never reaches them. Neither does one published as a pre-release: the website lists it as a test version and keeps the Download button on the latest full one.

## Where the DMGs live

On GitHub Releases in this repository, outside the git history, so old versions never make cloning slower. Every version stays there for download unless its release is deleted. A separate repository for them would need a token that can write to it, one more secret to protect, and would part the DMGs from the source they are built from (decided 2026-12-19).

Signing uses the Developer ID Application certificate of team AA4BN76SVR and an App Store Connect API key, stored in the repository as secrets (`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_API_KEY_P8`) and variables (`APPLE_SIGNING_IDENTITY`, `APPLE_TEAM_ID`, `APPLE_API_KEY`, `APPLE_API_ISSUER`). The certificate expires in December 2027: make a new one on developer.apple.com, export it as .p12 and replace the two certificate secrets. If the key leaks, revoke it in App Store Connect → Users and Access → Integrations and store a new one.
