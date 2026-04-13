# ptt-transcriber

`ptt-transcriber` is a cross-platform push-to-talk transcription daemon, built in Rust.

Hold a global shortcut, speak, release. The transcribed text lands in the active application or falls back to the clipboard. The daemon core runs inside a minimal Tauri 2.x tray-first shell on Linux X11, macOS, and Windows.

## What exists now

The workspace contains five library crates and one application binary:

- **ptt-config** -- config schema, defaults, TOML loading/saving, validation
- **ptt-core** -- minimal push-to-talk state machine (`Idle`, `Recording`)
- **ptt-audio** -- recording session boundary, normalized audio contract, CPAL recorder
- **ptt-transcription** -- `Transcriber` trait, `whisper-rs` backend, model download/caching, GPU-aware capability reporting, hardware-aware model selection
- **ptt-output** -- `OutputSink` trait, delivery request/outcome model, platform adapters (enigo injection + arboard clipboard)

The app layer (`apps/ptt-transcriber`) wires these into an orchestrator, runtime bridge, hotkey adapter, structured logging, long-lived daemon loop, and a minimal Tauri tray shell. All three platforms (Linux X11, macOS, Windows) have full daemon wiring: threaded daemon loop, tray status updates, hotkey adapters, and output adapters. Linux X11 and macOS are validated end-to-end. Windows is code-complete and pending smoke testing on real hardware.

## What does not exist yet

- **Visual recording indicator** -- beyond the tray icon
- **Audio cues** -- optional start/stop sounds
- **Windows smoke testing** -- full daemon wiring exists, pending end-to-end validation on real hardware
- **Installable artifacts** -- AppImage, .dmg, Windows installer

## Target platforms

- **Linux X11** -- daily-driver target, full end-to-end pipeline validated
- **macOS** -- fully wired and validated on Apple Silicon (M4) with Metal GPU
- **Windows** -- fully wired (daemon thread, tray status, CUDA/Vulkan GPU); pending end-to-end smoke testing
- **Wayland** -- excluded for now; both hotkey capture and synthetic input are harder there

## Constraints that still hold

- Batch transcription on release, not streaming partials
- Local-first `whisper-rs` with CPU as the required baseline; GPU is a performance path
- Hosted API transcription is not in the current scope
- CPAL is used from the released crate; native PipeWire host support is merged upstream but unreleased

## Local development

The repo uses `just` for quality gates:

- `just quality` -- format check, clippy, tests, build
- `just quality-gpu-linux` -- no-default-features transcription check plus the validated Linux GPU matrix

GPU build flags:

- CUDA (Linux/Windows): `CMAKE_CUDA_ARCHITECTURES=86-real`
- Vulkan (Linux/Windows): `GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF`
- Metal (macOS): `cargo run -p ptt-transcriber --features=gpu-metal`

## Document map

- [`docs/mvp.md`](docs/mvp.md) -- product scope, supported platforms, and non-goals
- [`docs/architecture.md`](docs/architecture.md) -- system structure, runtime flow, and technical decisions
- [`docs/implementation-plan.md`](docs/implementation-plan.md) -- phased implementation order in small testable slices
- [`docs/testing-strategy.md`](docs/testing-strategy.md) -- unit, contract, integration, and manual verification strategy
- [`docs/README.md`](docs/README.md) -- recommended reading order

## Next phase

The daemon core is complete, and the current shell now includes:

1. A minimal tray-first Tauri shell with stateful tray icons
2. Help / About and Open Config Folder tray actions
3. A minimal settings window with restart-required save flow
4. Capability controls for GPU preference, curated model presets, and language / auto-detect mode

The locked next sequence is:

1. Windows end-to-end smoke testing
2. Status indicator and recording overlay
3. Optional audio cues
4. Packaging and release hardening

See [`docs/implementation-plan.md`](docs/implementation-plan.md) for the full breakdown.
