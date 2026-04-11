# ptt-transcriber

`ptt-transcriber` is a docs-first Rust project for a push-to-talk transcription daemon.

The intended MVP is a background application for **Windows**, **macOS**, and **Linux X11** that:
- listens for a global hold-to-record shortcut,
- captures audio from the selected microphone only while the shortcut is held,
- transcribes on release,
- inserts the resulting text into the active app or falls back to the clipboard.

## Current status

Docs scaffold, workspace bootstrap, and the config/core/audio slices are implemented and committed locally. The next implementation slice is the transcription boundary (Milestone 4).

## MVP direction

- **MVP platforms:** Windows, macOS, Linux X11
- **Not in MVP:** Wayland support, streaming partial transcripts, hosted API transcription, multi-profile UX, app-specific paste strategies
- **Initial shape:** background daemon with explicit control/config surfaces and a narrow, testable core loop
- **Transcription direction:** local-first `whisper-rs` with first-class GPU-aware architecture; CPU baseline is required and must always work; hosted API transcription is not part of the MVP; backend abstraction stays narrow for future optional expansion

## Document map

- [`docs/mvp.md`](docs/mvp.md) — product scope, supported platforms, and non-goals
- [`docs/architecture.md`](docs/architecture.md) — system structure, runtime flow, and technical decisions
- [`docs/implementation-plan.md`](docs/implementation-plan.md) — phased implementation order in small testable slices
- [`docs/testing-strategy.md`](docs/testing-strategy.md) — unit, contract, integration, and manual verification strategy
- [`docs/README.md`](docs/README.md) — recommended reading order

## Planning constraints already locked

- Wayland is excluded from the MVP.
- We are not depending on unreleased CPAL features for the initial build.
- CPAL is treated as working on PipeWire-based Linux systems today through released compatibility paths; native PipeWire backend support is upstream but unreleased.

## Next implementation slice

The next task is the transcription boundary (Milestone 4): a narrow transcription trait, `whisper-rs` adapter, model management/warmup, GPU-aware configuration, and CPU fallback verification.
