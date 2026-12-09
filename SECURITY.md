# Security

Zpeak reads the text you select and types into other apps, so it runs with macOS Accessibility permission. Please treat problems in that area seriously and report them privately.

## Reporting a vulnerability

Use GitHub's private reporting: on the repository's **Security** tab, choose **Report a vulnerability**. Please don't open a public issue.

Include what you found, how to reproduce it, and the Zpeak and macOS versions. You should get a reply within a week. Once a fix is released, the advisory is published with credit to you, unless you'd rather stay anonymous.

## Supported versions

Only the latest release gets fixes.

## What Zpeak does with your data

- Speech recognition, synthesis and every Skill run on your Mac. Zpeak's only network requests download models, each checked against a pinned SHA-256:
  - the speech model during Setup, from sherpa-onnx's release on GitHub;
  - the Language Model (Summarize and Explain), from Hugging Face, when you choose to download it in Settings → Skills;
  - the Decision Model (Commands) and the translation models (Translate), from [devlexnet/zpeak-models](https://github.com/devlexnet/zpeak-models), when you turn Commands on or first use a language.
- Audio is never written to disk. History (off by default) is stored locally in `~/Library/Application Support/net.devlex.zpeak/history.sqlite`.
- The log (`~/Library/Logs/net.devlex.zpeak/Zpeak.log`) holds timings and errors, never the text you read or dictate.
- Each release lists the DMG's SHA-256, and releases from the public repository carry a GitHub build attestation (`gh attestation verify Zpeak_….dmg -R devlexnet/zpeak`).
- Releases are signed with the maintainer's Developer ID and notarised by Apple, so macOS checks them before the first open (`spctl -a -vv /Applications/Zpeak.app` shows the signer). Download Zpeak only from this repository's Releases page.
