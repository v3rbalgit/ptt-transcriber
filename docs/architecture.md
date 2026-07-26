# Architecture

## Summary

`ptt-transcriber` is a single-user background daemon with a narrow, testable core loop:

**hotkey press -> begin capture -> hotkey release -> stop capture -> normalize audio -> transcribe -> optional text translation -> inject text**

The main architectural goal is to isolate the OS-facing parts of the system from the domain flow so the core behavior stays testable without depending on actual keyboard hooks, microphones, or desktop sessions.

The core pipeline is wired end to end on all three target platforms: real hotkey adapter, threaded daemon loop with tray status updates, structured logging, and a minimal Tauri tray shell. Linux X11 and macOS are validated end-to-end (macOS on Apple Silicon M4 with Metal GPU). Windows is code-complete with full daemon wiring and pending smoke testing on real hardware. The next major work is Windows validation, richer tray/window UX, and release hardening.

## Key decisions

### 1. Background daemon first

The product is a utility, not a document editor. The daemon owns the runtime loop and exposes only minimal control and config entry points. The daemon core is the source of truth; the Tauri shell wraps it as a tray-first UX surface.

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
ptt-core          Minimal push-to-talk state machine (Idle/Recording)
ptt-audio         Recording session boundary, normalized audio contract, warmed CPAL recorder with pre-roll
ptt-transcription Transcriber trait, whisper-rs backend, model download/caching, GPU-aware config
ptt-translation   Translator trait, CTranslate2/M2M100 backend, verified model bundle management
ptt-output        OutputSink trait, delivery request/outcome model, platform adapters (enigo + arboard)
```

The app layer (`apps/ptt-transcriber`) contains:

- **orchestrator.rs** -- `AppOrchestrator<T, S, R>` coordinates press/release events into recording, transcription, and delivery. Tested with fakes for all three boundaries.
- **runtime.rs** -- `AppRuntime<T, S>` composes transcription, optional translation, and delivery. Tested with fakes, including an exact transcript handoff assertion.
- **output.rs** -- `AppOutput<S>` wraps an `OutputSink` with a `DeliveryRequest`. Constructs platform-specific sinks from config.
- **hotkey.rs** -- `HotkeyAdapter` trait and platform implementations (Linux X11, macOS, Windows) via `global-hotkey`. Includes X11 session validation.
- **logging.rs** -- Structured logging via `tracing`. Supports console, file (dual), and off modes. Rolling daily log files with configurable level.
- **main.rs** -- Entry point. Loads config, initializes logging, boots the minimal Tauri shell, warms the recorder, performs startup model readiness, builds the platform runtime, registers the real hotkey adapter, and runs the daemon loop with SIGINT/SIGTERM shutdown.

## Runtime components

### Config service

Owns user-configured values: selected microphone, shortcut, output mode, source language, translation target, model paths, and GPU preference.

### Hotkey adapter

Owns OS-specific registration and emits domain-level events like `Pressed` and `Released`. All three platforms (Linux X11, macOS, Windows) have implementations via `global-hotkey`. The Linux adapter validates that an X11 session is available before attempting registration.

### Recording session

Owns microphone lifecycle and raw sample collection for a single hold-to-record interaction. CPAL is the settled recording path. The recorder now keeps the input stream warm, fills a bounded pre-roll buffer continuously, and seeds each new recording session from that buffer before live audio continues into the same session. The `RecordingPort` trait remains as a testing seam around the orchestrator.

### Audio normalization pipeline

Converts captured input into the format expected by the transcription backend. This stage is explicit because it is easy to blur into device code otherwise.

### Transcription adapter

Accepts prepared audio and returns either a transcript or a typed failure. The current and only backend is `whisper-rs`, running locally. The adapter boundary is narrow: a trait that takes normalized PCM and returns a validated transcript or a typed error.

Whisper always runs its transcription task. It selects or detects the source language before inference and stores that ISO code on the `Transcript` value. Translation settings do not alter Whisper decoding or model selection.

The backend abstraction is intentionally minimal. It exists so a future hosted API or alternate local runtime can be added without reshaping the orchestrator, but multi-backend support is not a current goal.

#### Model lifecycle

The `whisper-rs` adapter owns model download, caching, and warmup:

- On startup, check for the configured model file in the local cache directory. If missing, begin a managed download and keep transcription unavailable until the model is ready.
- Model warmup (initial load into memory) happens at startup or on first use, not on every transcription call.
- Model selection is configurable. The default is `base.en` quantized (Q5), balancing accuracy and memory for typical 10-15s push-to-talk clips.

### Translation adapter

When translation is enabled, `AppRuntime` passes the exact validated Whisper transcript to the `Translator` boundary before delivery. The production adapter uses CTranslate2 with an int8 conversion of Meta's MIT-licensed M2M100 418M checkpoint. The model translates directly between the eight languages exposed in settings: English, Czech, Slovak, German, Spanish, French, Italian, and Portuguese.

M2M100 requires explicit source and target language tokens. The source token comes from the language metadata attached by Whisper; the target token comes from settings. If both languages are the same, the runtime preserves the transcript without running inference.

The translation adapter is CPU-based on all platforms. CTranslate2 is statically compiled into the Rust application, uses Apple Accelerate and Ruy on macOS, and uses its portable Ruy CPU path on Linux and Windows. This keeps translation independent of the Whisper GPU backend and avoids Python, a sidecar service, or a system-installed runtime.

#### Translation model lifecycle

Translation uses a four-file CTranslate2 model bundle totaling about 496 MB. On startup with translation enabled:

- check each cached artifact's exact size and SHA-256;
- download only missing or corrupted files from a pinned immutable revision;
- stream each artifact through SHA-256 into a `.part` file;
- atomically rename only after the size and checksum match;
- load CTranslate2 only after the complete bundle passes the readiness probe.

The base checkpoint is `facebook/m2m100_418M`; the pinned int8 conversion declares the same MIT license and records its conversion command. Model download is the only network-dependent step. Transcription and translation inference remain local.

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
- Metal build on macOS with `--features=gpu-metal`

### Output adapter

Attempts to insert text into the current target application and falls back to the clipboard when injection is not possible.

All three platforms have adapter implementations:

- **Linux X11**: enigo for native text injection, arboard for clipboard-only mode
- **macOS**: enigo for native text injection, arboard for clipboard-only mode
- **Windows**: enigo for native text injection, arboard for clipboard-only mode

macOS adapters are validated end-to-end on Apple Silicon. Windows adapters compile and pass unit tests but have not been smoke-tested on real hardware.

### Current desktop shell

All three platforms run inside a minimal tray-first Tauri desktop shell. Today it provides:

- a hidden main window
- a tray / menu-bar entry point
- startup status reporting through the tray menu and tooltip
- a quit action
- single-instance enforcement
- a dedicated settings window with restart-required save flow
- Help / About window

### Next UX phases

The next shell phases add:

- a visual recording indicator
- optional audio cues

The shell should observe and control the existing daemon core rather than replacing it.

### Orchestrator

Coordinates the state transitions and is the only layer that knows the full end-to-end flow. It is wired with fakes in tests and with real adapters on Linux X11 in the binary.

## State model

The daemon's core state machine stays intentionally small:

- `Idle`
- `Recording`

The richer runtime phases live in the app layer around the core state machine:

- stopping the recorder
- transcribing captured audio
- translating the exact transcript when enabled
- delivering the final transcript or translation
- surfacing errors without corrupting the next cycle

Invariants:

- only one active recording session at a time
- repeated press events while already recording are ignored
- release without an active recording is a no-op
- a failed delivery surfaces as a typed error and does not corrupt the next cycle

## Runtime flow

1. The daemon loads config and initializes structured logging.
2. The transcription model is loaded or downloaded; GPU capability is reported.
3. If translation is enabled, its verified CTranslate2 model bundle is loaded or downloaded.
4. The hotkey adapter registers the global shortcut.
5. The Tauri shell starts and exposes the tray entry point.
6. The daemon loop begins:
   a. The hotkey adapter emits `Pressed`.
   b. The orchestrator starts a recording session.
   c. The hotkey adapter emits `Released`.
   d. The orchestrator closes the recording session and hands audio to normalization.
   e. Whisper produces a source-language transcript tagged with its selected or detected language.
   f. When enabled, M2M100 translates that exact transcript into the configured target language.
   g. The output adapter attempts insertion.
7. If SIGINT or SIGTERM is received, the loop exits cleanly between poll intervals.

## Platform boundaries

### Linux X11

The reference platform. Full adapter wiring exists for hotkey (global-hotkey), output (enigo + arboard), daemon loop, structured logging, warmed capture, and the minimal Tauri tray shell. End-to-end validated.

### macOS

Full daemon wiring: threaded daemon loop with tray status updates, hotkey adapter, output adapters, Metal GPU acceleration. End-to-end validated on Apple Silicon (M4). Metal GPU path confirmed working.

### Windows

Full daemon wiring: threaded daemon loop with tray status updates, hotkey adapter, output adapters, CUDA/Vulkan GPU support. Code-complete but not yet smoke-tested on real Windows hardware.

## Failure handling

The architecture assumes failure is normal and recoverable.

- Microphone unavailable: fail the session cleanly.
- Hotkey registration conflict: fail early and visibly.
- Transcription error: preserve enough context for retry or reporting.
- Translation error: stop before delivery so source and translated text are never silently confused.
- Output failure: surface the injection error cleanly so the next cycle can continue.

## What this architecture deliberately postpones

- Wayland-specific backends
- Streaming transcript UX
- Multi-profile support
- Hosted API transcription backends
- Multiple simultaneous transcription backends
- Window-first UX (the product is tray-first, not window-first)

These can all be layered later if the daemon and adapter boundaries stay clean.
