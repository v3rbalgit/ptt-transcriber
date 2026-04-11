# ptt-transcriber

`ptt-transcriber` is a docs-first Rust project for a push-to-talk transcription daemon.

The intended MVP is a background application for **Windows**, **macOS**, and **Linux X11** that:
- listens for a global hold-to-record shortcut,
- captures audio from the selected microphone only while the shortcut is held,
- transcribes on release,
- inserts the resulting text into the active app or falls back to the clipboard.

## Current status

Docs scaffold, workspace bootstrap, config/core/audio slices, the transcription boundary, the `whisper-rs` backend, model download/readiness, GPU-aware capability reporting, and the first Linux X11 output adapters are implemented and committed locally.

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

## Local development workflow

This repo now uses `just` for the common local quality gates:

- `just quality` — format check, clippy, tests, and build
- `just quality-gpu-linux` — no-default-features transcription check plus the validated Linux GPU matrix

The Linux GPU recipes bake in the current known-good local overrides:

- CUDA: `CMAKE_CUDA_ARCHITECTURES=86-real`
- Vulkan: `GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF`

## Next implementation slice

The current remaining validation gap inside Milestone 4 is **Metal/macOS-specific GPU verification**. On this Linux machine, the validated matrix is:

- CPU/default build
- `ptt-transcription` with `--no-default-features`
- `gpu-cuda` with `CMAKE_CUDA_ARCHITECTURES=86-real`
- `gpu-vulkan` with `GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF`

The current output delivery status is:

- pure `ptt-output` boundary implemented
- Linux X11 clipboard adapter via `arboard`
- Linux X11 paste adapter via `xdotool`
- `xdotool` treated as an **optional runtime dependency**; if it is unavailable, delivery falls back to clipboard-only behavior
- `xdotool` is a current Linux X11 bridge, not the intended long-term cross-platform solution; the expected follow-up direction is to converge on `enigo` as the native cross-platform adapter path once the current X11 milestone work is complete

After that, the next implementation slice is **app-level output orchestration** and then end-to-end daemon orchestration.
