# Docs overview

Read these documents in order:

1. [`mvp.md`](mvp.md) -- product scope, supported platforms, and non-goals
2. [`architecture.md`](architecture.md) -- system structure, runtime flow, and technical decisions
3. [`implementation-plan.md`](implementation-plan.md) -- phased implementation order in small testable slices
4. [`testing-strategy.md`](testing-strategy.md) -- unit, contract, integration, and manual verification strategy

This order moves from product boundary to system shape to execution order to verification.

## Notes

- The project is in a production-shaping phase. The core pipeline is wired end to end on Linux X11; the remaining work is tray UX, structured logging, platform parity, and release hardening.
- Linux X11 is the daily-driver target. macOS and Windows are later parity work.
- Wayland is excluded for now.
- CPAL/PipeWire wording: released CPAL works on PipeWire-based systems through compatibility layers; native PipeWire host support is merged upstream but unreleased.
- Transcription: local-first `whisper-rs`, first-class GPU-aware architecture, CPU baseline required, hosted API transcription not in scope.
- GPU validation is environment-specific: CUDA and Vulkan validated on Linux with explicit build overrides; Metal pending on macOS.
- Current Linux X11 output uses arboard for clipboard-only mode and enigo for native injection.
- Linux X11 hotkey capture and the daemon loop both exist; tray shell and richer UX still do not.
