# Security

Zpeak reads the text you select and types into other apps, so it runs with macOS Accessibility permission. Please treat problems in that area seriously and report them privately.

## Reporting a vulnerability

Use GitHub's private reporting: on the repository's **Security** tab, choose **Report a vulnerability**. Please don't open a public issue.

Include what you found, how to reproduce it, and the Zpeak and macOS versions. You should get a reply within a week. Once a fix is released, the advisory is published with credit to you, unless you'd rather stay anonymous.

## Supported versions

Only the latest release gets fixes.

## What Zpeak does with your data

- Speech recognition and synthesis run on your Mac. Zpeak makes no network requests except downloading the speech model during Setup, from its upstream release, checked against a pinned SHA-256.
- Audio is never written to disk. History (off by default) is stored locally in `~/Library/Application Support/net.devlex.zpeak/history.sqlite`.
- The log (`~/Library/Logs/net.devlex.zpeak/Zpeak.log`) holds timings and errors, never the text you read or dictate.
- Builds are not yet signed or notarised by Apple. Download Zpeak only from this repository's Releases page.
