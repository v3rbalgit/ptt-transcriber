# Security policy

## Reporting a vulnerability

Please do **not** file a public GitHub issue for security vulnerabilities. Instead, use GitHub's private vulnerability reporting to open a confidential advisory:

<https://github.com/v3rbalgit/ptt-transcriber/security/advisories/new>

That channel notifies only the maintainer and keeps the report out of the public issue tracker.

Please include:

- A description of the vulnerability.
- Steps to reproduce (or a proof-of-concept).
- The app version, OS, and install source (GitHub Release or built from source).
- Any relevant log excerpts or stack traces.
- Your disclosure timeline expectations, if any.

I'll acknowledge receipt within 7 days. For low-severity issues I may propose coordinated disclosure along with the next release.

## Supported versions

ptt-transcriber is pre-1.0. Security fixes are applied to the most recent minor release; older minors are not maintained. Once a 1.0 release ships, this section will be updated with a stable support policy.

## Threat model (brief)

ptt-transcriber runs as a user-level process with access to:

- Global hotkeys (via `global-hotkey`).
- The default microphone (via CPAL).
- The system clipboard and synthetic keystrokes (via `arboard` and `enigo`).
- A local directory for config and log files.
- An outbound HTTPS connection to download Whisper model weights on first run.

The app does **not** send audio or transcripts anywhere. No telemetry, no analytics, no phone-home. If you observe network activity beyond the initial model download, that would be a high-priority bug.
