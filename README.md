# ptt-transcriber

`ptt-transcriber` is a docs-first Rust project for a push-to-talk transcription daemon.

The intended MVP is a background application for **Windows**, **macOS**, and **Linux X11** that:
- listens for a global hold-to-record shortcut,
- captures audio from the selected microphone only while the shortcut is held,
- transcribes on release,
- inserts the resulting text into the active app or falls back to the clipboard.

## Current status

This repository is intentionally starting with planning and system design before any Rust workspace setup. The goal is to freeze scope, architecture, and test boundaries before writing implementation code.

## MVP direction

- **MVP platforms:** Windows, macOS, Linux X11
- **Not in MVP:** Wayland support, streaming partial transcripts, GPU acceleration, multi-profile UX, app-specific paste strategies
- **Initial shape:** background daemon with explicit control/config surfaces and a narrow, testable core loop
- **Backend direction:** local-first transcription with a clean abstraction so later backends can be added without reshaping the daemon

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

## Next step after docs sign-off

Once the docs are accepted, the next task is to create the Rust workspace around the implementation slices already defined here.
