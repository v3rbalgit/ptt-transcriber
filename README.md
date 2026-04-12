# ptt-transcriber

`ptt-transcriber` is a Linux-first push-to-talk transcription daemon, built in Rust.

Hold a global shortcut, speak, release. The transcribed text lands in the active application or falls back to the clipboard. The long-term shape is a production tray application; the current codebase is a useful-daemon foundation with the core pipeline wired end to end on Linux X11.

## What exists now

The workspace contains five library crates and one application binary:

- **ptt-config** -- config schema, defaults, TOML loading, validation
- **ptt-core** -- push-to-talk state machine (`Idle`, `Recording`, `Stopping`, `Transcribing`, `Delivering`, `Error`)
- **ptt-audio** -- recording session boundary, normalized audio contract, CPAL recorder
- **ptt-transcription** -- `Transcriber` trait, `whisper-rs` backend, model download/caching, GPU-aware capability reporting
- **ptt-output** -- `OutputSink` trait, delivery request/outcome model, Linux X11 clipboard adapter (arboard) and native enigo injection

The app layer (`apps/ptt-transcriber`) wires these into an orchestrator, runtime bridge, hotkey adapter, and daemon loop, all tested with fakes where appropriate. On Linux X11, the binary now runs the real capture -> transcribe -> inject loop as a long-lived daemon process.

## What does not exist yet

- **Hotkey adapter parity** -- only Linux X11 is implemented today
- **Daemon shell UX** -- the daemon loop exists, but tray/logging/user-facing control surfaces are still missing
- **Tray shell** -- no system tray integration
- **Native text injection parity** -- Linux X11 uses enigo; other platforms still need their adapters
- **macOS/Windows runtime parity** -- only Linux X11 has output and runtime wiring; other platforms have model-readiness checks only

## Target platforms

- **Linux X11** -- immediate daily-driver target
- **macOS** -- later parity work (Metal validation still pending, no output adapter yet)
- **Windows** -- later parity work (no output adapter yet)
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

Linux GPU build overrides baked into the recipes:

- CUDA: `CMAKE_CUDA_ARCHITECTURES=86-real`
- Vulkan: `GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF`

## Document map

- [`docs/mvp.md`](docs/mvp.md) -- product scope, supported platforms, and non-goals
- [`docs/architecture.md`](docs/architecture.md) -- system structure, runtime flow, and technical decisions
- [`docs/implementation-plan.md`](docs/implementation-plan.md) -- phased implementation order in small testable slices
- [`docs/testing-strategy.md`](docs/testing-strategy.md) -- unit, contract, integration, and manual verification strategy
- [`docs/README.md`](docs/README.md) -- recommended reading order

## Next phase

The project is entering a production-shaping phase. The locked sequence is:

1. Documentation re-baseline (this pass)
2. Output boundary redesign for native injection path
3. Enigo migration on Linux X11
4. Real hotkey adapter
5. Long-lived daemon loop
6. Structured logging and failure UX
7. Tray shell
8. Platform parity work (macOS, Windows)
9. Packaging and release hardening

See [`docs/implementation-plan.md`](docs/implementation-plan.md) for the full breakdown.
