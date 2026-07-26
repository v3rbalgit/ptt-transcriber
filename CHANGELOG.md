# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Transcript-first on-device translation: Whisper produces source text, then M2M100 418M int8 translates that exact transcript through CTranslate2.
- Translation targets for English, Czech, Slovak, German, Spanish, French, Italian, and Portuguese, with configured or automatically detected source language.
- Verified first-run translation model management using an immutable revision, exact byte counts, and SHA-256 checksums.
- Source-language metadata on transcripts and typed translation/model lifecycle failures.

## [0.1.0] - 2026-07-20

### Added

- Push-to-talk transcription: hold the configured global hotkey to record, release to transcribe and deliver.
- Local transcription via [whisper.cpp](https://github.com/ggerganov/whisper.cpp); no cloud, no API keys, no data leaves the machine.
- Hardware-aware model auto-selection from Base English to Large v3 Turbo, based on detected RAM and GPU availability.
- GPU acceleration behind Cargo features: `gpu-metal` (macOS), `gpu-vulkan` (Linux/Windows), `gpu-cuda` (Linux/Windows, advanced).
- System tray application with status indicators (waiting, recording, transcribing, error), settings, help/about, and open-config-folder actions.
- Settings window covering hotkey shortcut, output mode, GPU preference, model preset, language, and logging mode.
- Live-apply for output mode and transcription language; other fields prompt for an in-app restart.
- Output modes: inject text into the active application (with clipboard fallback) or clipboard-only.
- Cross-platform text injection via `enigo` (x11rb on Linux X11, CGEvent on macOS, SendInput on Windows).
- Atomic config persistence with validation and TOML round-tripping.
- Rotating log files, console logging, or disabled logging via a single `logging.mode` switch.
- Single-instance enforcement and clean shutdown via the system tray Quit action.

### Known limitations

- Wayland is not supported (global hotkeys and synthetic input lack stable APIs).
- Pre-built Linux/Windows binaries require an x86-64 CPU with AVX2 (2013+); macOS binaries are Apple Silicon only.
- Binaries are not code-signed: macOS Gatekeeper and Windows SmartScreen will warn on first run. See install instructions for the per-platform workaround.

[Unreleased]: https://github.com/v3rbalgit/ptt-transcriber/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/v3rbalgit/ptt-transcriber/releases/tag/v0.1.0
