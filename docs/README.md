# Docs overview

Read these documents in order:

1. [`mvp.md`](mvp.md)
2. [`architecture.md`](architecture.md)
3. [`implementation-plan.md`](implementation-plan.md)
4. [`testing-strategy.md`](testing-strategy.md)

This order moves from product boundary to system shape to execution order to verification.

## Notes

- The MVP explicitly excludes Wayland.
- The CPAL/PipeWire wording in these docs is intentionally precise: released CPAL works on PipeWire-based systems today through compatibility layers, while native PipeWire host support is merged upstream but not yet part of the released crate we plan to start from.
- Transcription direction: local-first `whisper-rs`, first-class GPU-aware architecture, CPU baseline required, hosted API transcription excluded from MVP. Backend abstraction stays narrow for future optional expansion.
- Milestone 4 is well underway: transcription boundary, `whisper-rs` backend, model readiness, and GPU-aware capability reporting are implemented.
- Local GPU validation is environment-specific, not universal: CUDA and Vulkan are validated with explicit build overrides on Linux; Metal remains a macOS-only validation target.
