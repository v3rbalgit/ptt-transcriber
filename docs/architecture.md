# Architecture

## Summary

`ptt-transcriber` is a single-user background daemon with a narrow, testable core loop:

**hotkey press -> begin capture -> hotkey release -> stop capture -> normalize audio -> transcribe -> inject text**

The main architectural goal is to isolate the OS-facing parts of the system from the domain flow so the core behavior stays testable without depending on actual keyboard hooks, microphones, or desktop sessions.

The project is in a production-shaping phase. The core pipeline is wired end to end on Linux X11 with a real hotkey adapter, a real daemon loop, and fake-based coverage around the main seams. The remaining work is structured logging, tray integration, platform parity, and release hardening.

## Key decisions

### 1. Background daemon first

The product is a utility, not a document editor. The daemon owns the runtime loop and exposes only minimal control and config entry points. The long-term shape is a tray application, but the daemon loop and adapter boundaries must stabilize before the tray shell is added.

### 2. Batch transcription on release

Transcription happens after the shortcut is released, not as streaming partials. This keeps the state machine small and avoids instability around duplicates, cancellations, and UI feedback.

### 3. Linux X11 is the daily-driver target

Linux X11 is the immediate target where all adapters are wired. macOS and Windows are later parity work, not current equals. Wayland is excluded because it complicates both global hotkey capture and synthetic input.

### 4. Use released CPAL

Released CPAL works on PipeWire-based Linux systems through compatibility layers. Native PipeWire host support is merged upstream but not part of the released crate. The project starts from the released crate and does not depend on unreleased features.

### 5. Native injection is the default path

Linux X11 output now uses enigo for native text injection. Clipboard delivery remains as an explicit mode, but subprocess-based paste triggering is no longer part of the intended architecture.

## Current crate structure

```
ptt-config        Config schema, defaults, TOML loading, validation
ptt-core          Push-to-talk state machine (Idle/Recording/Stopping/Transcribing/Delivering/Error)
ptt-audio         Recording session boundary, normalized audio contract, CPAL recorder
ptt-transcription Transcriber trait, whisper-rs backend, model download/caching, GPU-aware config
ptt-output        OutputSink trait, delivery request/outcome model, Linux X11 adapters
```

The app layer (`apps/ptt-transcriber`) contains:

- **orchestrator.rs** -- `AppOrchestrator<T, S, R>` coordinates press/release events into recording, transcription, and delivery. Tested with fakes for all three boundaries.
- **runtime.rs** -- `AppRuntime<T, S>` bridges transcription and delivery. Tested with fakes.
- **output.rs** -- `AppOutput<S>` wraps an `OutputSink` with a `DeliveryRequest`. Constructs the Linux X11 sink from config.
- **main.rs** -- Entry point. Performs startup model readiness, builds the Linux runtime, registers the real hotkey adapter, and runs the daemon loop.

## Runtime components

### Config service

Owns user-configured values: selected microphone, shortcut, output mode, model path, and GPU preference.

### Hotkey adapter

Owns OS-specific registration and emits domain-level events like `Pressed` and `Released`. Linux X11 is implemented via `global-hotkey`; other platforms remain later parity work.

### Recording session

Owns microphone lifecycle and raw sample collection for a single hold-to-record interaction. CPAL is the settled recording path. The `RecordingPort` trait remains as a testing seam around the orchestrator.

### Audio normalization pipeline

Converts captured input into the format expected by the transcription backend. This stage is explicit because it is easy to blur into device code otherwise.

### Transcription adapter

Accepts prepared audio and returns either a transcript or a typed failure. The current and only backend is `whisper-rs`, running locally. The adapter boundary is narrow: a trait that takes normalized PCM and returns a transcript string or a typed error.

The backend abstraction is intentionally minimal. It exists so a future hosted API or alternate local runtime can be added without reshaping the orchestrator, but multi-backend support is not a current goal.

#### Model lifecycle

The `whisper-rs` adapter owns model download, caching, and warmup:

- On startup, check for the configured model file in the local cache directory. If missing, begin a managed download and keep transcription unavailable until the model is ready.
- Model warmup (initial load into memory) happens at startup or on first use, not on every transcription call.
- Model selection is configurable. The default is `base.en` quantized (Q5), balancing accuracy and memory for typical 10-15s push-to-talk clips.

#### GPU-aware configuration

GPU acceleration is a first-class path where available, not an afterthought:

- The build strategy produces GPU-capable builds where appropriate: CUDA (NVIDIA), Metal (macOS), Vulkan (Linux Intel/AMD). At runtime, the adapter reports which compiled path the current build contains and applies the configured accelerator preference.
- CPU is the required baseline. Every transcription path must work on CPU alone. GPU is a performance improvement, not a functional gate.
- The config surface exposes accelerator preference (`auto` or `cpu_only`) and startup reporting shows the effective execution path.
- Validation is backend-specific, not universal: CUDA, Vulkan, and Metal are built and verified on the environments that actually support those toolchains.

#### Current backend validation boundary

- CPU/default build on Linux
- no-default-features boundary for `ptt-transcription`
- CUDA build on Linux with `CMAKE_CUDA_ARCHITECTURES=86-real`
- Vulkan build on Linux with `GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF`
- Metal remains deferred to macOS validation (not buildable on Linux)

### Output adapter

Attempts to insert text into the current target application and falls back to the clipboard when insertion is not possible.

Current Linux X11 implementation:

- Native text injection uses `enigo`
- Clipboard read/write uses `arboard` for explicit clipboard-only mode
- The old xdotool paste bridge has been removed

### Orchestrator

Coordinates the state transitions and is the only layer that knows the full end-to-end flow. It is wired with fakes in tests and with real adapters on Linux X11 in the binary.

## State model

The daemon's core state machine stays intentionally small:

- `Idle`
- `Recording`
- `Stopping`
- `Transcribing`
- `Delivering`
- `Error`

Invariants:

- only one active recording session at a time
- repeated press events while already recording are ignored
- release without an active recording is a no-op
- a failed delivery surfaces as a typed error and does not corrupt the next cycle

## Runtime flow

1. The daemon loads config and initializes adapters.
2. The hotkey adapter emits `Pressed`.
3. The orchestrator starts a recording session.
4. The hotkey adapter emits `Released`.
5. The orchestrator closes the recording session and hands audio to normalization.
6. The transcription adapter produces a final transcript.
7. The output adapter attempts insertion.
8. If shutdown is requested, the loop exits cleanly between poll intervals.

## Platform boundaries

### Linux X11

The only platform with full adapter wiring today. X11-specific hotkey and output behavior are isolated inside platform adapters. Current output uses enigo for native injection and arboard for clipboard-only mode.

### macOS

Needs explicit handling for microphone and accessibility permissions. No output adapter exists yet. Metal GPU validation is pending. These are startup/runtime concerns around adapters, not reasons to complicate the domain flow.

### Windows

Needs a Windows-specific hotkey implementation and output insertion path. No output adapter exists yet. Those concerns should remain outside the orchestrator.

## Failure handling

The architecture assumes failure is normal and recoverable.

- Microphone unavailable: fail the session cleanly.
- Hotkey registration conflict: fail early and visibly.
- Transcription error: preserve enough context for retry or reporting.
- Output failure: surface the injection error cleanly so the next cycle can continue.

## What this architecture deliberately postpones

- Wayland-specific backends
- Streaming transcript UX
- Multi-profile support
- Hosted API transcription backends
- Multiple simultaneous transcription backends

These can all be layered later if the daemon and adapter boundaries stay clean.
