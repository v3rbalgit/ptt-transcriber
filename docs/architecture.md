# Architecture

## Summary

`ptt-transcriber` should start as a single-user background daemon with a narrow, testable core loop:

**hotkey press -> begin capture -> hotkey release -> stop capture -> normalize audio -> transcribe -> insert text -> fallback if needed**

The main architectural goal is to isolate the OS-facing parts of the system from the domain flow so the core behavior stays testable without depending on actual keyboard hooks, microphones, or desktop sessions.

## Key decisions

### 1. Background daemon first

The product is fundamentally a utility, not a document editor. The daemon should own the runtime loop and expose only minimal control/config entry points in the first implementation phase.

### 2. Batch transcription on release

The initial version should transcribe after the shortcut is released instead of trying to emit streaming partials. That keeps the state machine small and reduces instability around duplicates, cancellations, and UI feedback.

### 3. Platform support is intentionally narrow

The MVP supports Windows, macOS, and Linux X11 only. Wayland is excluded because it complicates both global hotkey capture and synthetic input behavior.

### 4. Use released CPAL as the starting point

We should begin from the released CPAL crate rather than depending on the GitHub branch.

Precise PipeWire wording for this project:

- Released CPAL works on PipeWire-based Linux systems today through compatibility layers commonly used on those systems.
- Native PipeWire host support has been merged upstream in CPAL but is not part of the released crate we plan to start from.

That means the MVP can target Linux desktop audio realistically without taking an unreleased dependency surface.

## Runtime components

### Config service

Owns user-configured values such as the selected microphone, shortcut, transcription backend choice, and output mode.

### Hotkey adapter

Owns OS-specific registration and emits domain-level events like `Pressed` and `Released`.

### Recording session

Owns microphone lifecycle and raw sample collection for a single hold-to-record interaction.

### Audio normalization pipeline

Converts captured input into the format expected by the chosen transcription backend. This stage should be explicit because it is easy to blur into device code otherwise.

### Transcription adapter

Accepts prepared audio and returns either a transcript or a typed failure. The initial and only MVP backend is `whisper-rs`, running locally. The adapter boundary is narrow: a trait that takes normalized PCM and returns a transcript string or a typed error. This keeps the daemon orchestration independent of the transcription implementation.

The backend abstraction is intentionally minimal for now. It exists so a future hosted API or alternate local runtime can be added without reshaping the orchestrator, but multi-backend support is not an MVP goal.

#### Model lifecycle

The `whisper-rs` adapter owns model download, caching, and warmup:

- On startup, check for the configured model file in the local cache directory. If missing, begin a managed download and keep transcription unavailable until the model is ready.
- Model warmup (initial load into memory) should happen at startup or on first use, not on every transcription call. The goal is to hide the one-time model load latency from the push-to-talk path.
- Model selection is configurable. The default is `base.en` quantized (Q5), balancing accuracy and memory for typical 10-15s push-to-talk clips.

#### GPU-aware configuration

GPU acceleration is a first-class path where available, not an afterthought:

- The release/build strategy should produce GPU-capable builds where appropriate: CUDA (NVIDIA), Metal (macOS), Vulkan (Linux/Intel/AMD). At runtime, the adapter reports which compiled path the current build contains and applies the configured accelerator preference.
- CPU is the required baseline. Every transcription path must work on CPU alone. GPU is a performance improvement, not a functional gate.
- The config surface exposes accelerator preference (`auto` or `cpu_only`) and startup reporting shows the effective execution path. Device-level selection is deferred until a later slice.
- Validation is backend-specific, not universal: CUDA, Vulkan, and Metal are expected to be built and verified on the environments that actually support those toolchains.

#### Current backend validation boundary

The current implementation has validated these execution/build paths:

- CPU/default build on Linux
- no-default-features boundary for `ptt-transcription`
- CUDA build on Linux with `CMAKE_CUDA_ARCHITECTURES=86-real`
- Vulkan build on Linux with `GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF`

Metal remains intentionally deferred to macOS validation because it is not buildable on Linux.

### Output adapter

Attempts to insert text into the current target application and falls back to the clipboard when insertion is not possible.

### Orchestrator

Coordinates the state transitions and is the only layer that knows the full end-to-end flow.

## State model

The daemon's core state machine should stay intentionally small:

- `Idle`
- `Recording`
- `Stopping`
- `Transcribing`
- `Delivering`
- `Error`

Important invariants:

- only one active recording session at a time,
- repeated press events while already recording are ignored,
- release without an active recording is a no-op,
- a failed delivery still preserves the transcript through fallback behavior.

## Runtime flow

1. The daemon loads config and initializes adapters.
2. The hotkey adapter emits `Pressed`.
3. The orchestrator starts a recording session.
4. The hotkey adapter emits `Released`.
5. The orchestrator closes the recording session and hands audio to normalization.
6. The transcription adapter produces a final transcript.
7. The output adapter attempts insertion.
8. If insertion fails, the transcript is copied to the clipboard and the failure is surfaced clearly.

## Platform boundaries

### Windows

Needs a Windows-specific hotkey implementation and output insertion path, but those concerns should remain outside the orchestrator.

### macOS

Needs explicit handling for microphone and accessibility-related permissions. Those are startup/runtime concerns around adapters, not reasons to complicate the domain flow.

### Linux X11

Needs X11-specific hotkey and output behavior. Linux desktop differences should be isolated inside platform adapters instead of branching through core logic.

Current output adapter choice for Linux X11:

- clipboard read/write/restore uses `arboard`
- paste triggering uses `xdotool`
- `xdotool` is treated as an optional runtime dependency rather than something assumed to be preinstalled
- if paste triggering is unavailable, the transcript remains on the clipboard as the fallback path
- this is a tactical X11-first implementation choice; the intended follow-up is to replace `xdotool` with a native cross-platform adapter path based on `enigo` once the current platform slice is stable

## Failure handling

The architecture assumes failure is normal and recoverable.

- Microphone unavailable: fail the session cleanly.
- Hotkey registration conflict: fail early and visibly.
- Transcription error: preserve enough context for retry or reporting.
- Output failure: clipboard fallback is mandatory.

## What this architecture deliberately postpones

- Wayland-specific backends
- Streaming transcript UX
- Multi-profile support
- Advanced tray/GUI management
- Hosted API transcription backends
- Multiple simultaneous transcription backends

Those can all be layered later if the initial daemon and adapter boundaries stay clean.
