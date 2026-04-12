# Docs overview

Read these documents in order:

1. [`mvp.md`](mvp.md) -- product scope, supported platforms, and non-goals
2. [`architecture.md`](architecture.md) -- system structure, runtime flow, and technical decisions
3. [`implementation-plan.md`](implementation-plan.md) -- phased implementation order in small testable slices
4. [`testing-strategy.md`](testing-strategy.md) -- unit, contract, integration, and manual verification strategy

This order moves from product boundary to system shape to execution order to verification.

## Notes

- The daemon core is complete: config, state machine, audio, transcription, output, orchestrator, daemon loop, structured logging, and hotkey adapters all exist and run end-to-end on Linux X11.
- The next phase is a Tauri 2.x tray-first shell that wraps the daemon core with a proper UX surface.
- Linux X11 is the daily-driver target. macOS and Windows have adapter code but have not been smoke-tested on real hardware.
- Wayland is excluded for now.
- CPAL/PipeWire wording: released CPAL works on PipeWire-based systems through compatibility layers; native PipeWire host support is merged upstream but unreleased.
- Transcription: local-first `whisper-rs`, first-class GPU-aware architecture, CPU baseline required, hosted API transcription not in scope.
- GPU validation is environment-specific: CUDA and Vulkan validated on Linux with explicit build overrides; Metal pending on macOS.
- All three platforms have enigo + arboard output adapters in code; only Linux X11 is validated end-to-end.
- Structured logging (tracing) is implemented; the tray-first desktop shell is the next phase.
