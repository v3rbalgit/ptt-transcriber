# Docs overview

Read these documents in order:

1. [`mvp.md`](mvp.md) -- product scope, supported platforms, and non-goals
2. [`architecture.md`](architecture.md) -- system structure, runtime flow, and technical decisions
3. [`implementation-plan.md`](implementation-plan.md) -- phased implementation order in small testable slices
4. [`testing-strategy.md`](testing-strategy.md) -- unit, contract, integration, and manual verification strategy

This order moves from product boundary to system shape to execution order to verification.

## Notes

- The daemon core is complete: config, state machine, audio, transcription, output, orchestrator, daemon loop, structured logging, and hotkey adapters all exist and run end-to-end.
- A minimal Tauri 2.x tray-first shell wraps the daemon core on all three platforms (Linux X11, macOS, Windows).
- All three platforms have full daemon wiring: threaded daemon loop with tray status updates, hotkey adapters, and output adapters (enigo + arboard).
- Linux X11 and macOS are validated end-to-end (macOS on Apple Silicon M4 with Metal GPU). Windows is code-complete and pending smoke testing on real hardware.
- Wayland is excluded for now.
- CPAL/PipeWire wording: released CPAL works on PipeWire-based systems through compatibility layers; native PipeWire host support is merged upstream but unreleased.
- Transcription: local-first `whisper-rs`, first-class GPU-aware architecture, CPU baseline required, hosted API transcription not in scope.
- GPU validation is environment-specific: CUDA and Vulkan validated on Linux with explicit build overrides; Metal validated on macOS Apple Silicon (M4).
- Structured logging (tracing) and the tray-first desktop shell are implemented; richer UX remains ahead.
