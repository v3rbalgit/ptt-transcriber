# Implementation plan

## Goal

Implement `ptt-transcriber` in small, testable slices that build on each other without forcing early platform coupling.

This plan intentionally starts with behavior and boundaries before infrastructure complexity.

## Milestone ordering

### Milestone 0 — docs-first repository

Purpose: freeze scope and architecture before code exists.

Deliverables:
- repository initialized
- core planning docs written
- MVP boundary explicit

Exit criteria:
- no unresolved scope contradictions in docs
- Wayland excluded consistently
- CPAL/PipeWire wording corrected consistently

### Milestone 1 — workspace bootstrap and domain skeleton

Purpose: create the Rust workspace only after the docs are accepted.

Status: **Done.** Docs scaffold, workspace bootstrap, config, core state machine, and audio boundary slices are implemented and committed locally.

Implemented:
- binary entrypoint for the daemon (`apps/ptt-transcriber`)
- library crates: `ptt-config`, `ptt-core`, `ptt-audio`
- config schema, defaults, validation, and explicit TOML loading
- push-to-talk state machine with full test coverage
- recording-session boundary and normalized audio contract

### Milestone 2 — push-to-talk state machine

Purpose: make the core behavior deterministic before touching real audio.

Suggested outputs:
- explicit state model
- press/release event handling
- session lifecycle rules

Test focus:
- duplicate press suppression
- release without active recording
- back-to-back sessions
- failure transitions

### Milestone 3 — recording session boundary

Purpose: define how the daemon starts and stops microphone capture without mixing device logic into orchestration.

Suggested outputs:
- audio capture abstraction
- sample collection contract
- normalized audio handoff type

Test focus:
- lifecycle start/stop behavior
- empty capture handling
- format normalization contract

### Milestone 4 — transcription boundary

Purpose: add local-first `whisper-rs` behind a stable, narrow interface with GPU-aware architecture and CPU baseline.

Status: **Mostly implemented.** The repo now includes:

- pure transcription boundary crate
- feature-gated `whisper-rs` backend
- local model path configuration and readiness probing
- managed local model download with temp-file validation
- GPU-aware configuration and startup capability reporting

Current local validation status:

- ✅ CPU/default path
- ✅ `ptt-transcription --no-default-features`
- ✅ `gpu-cuda` on Linux with `CMAKE_CUDA_ARCHITECTURES=86-real`
- ✅ `gpu-vulkan` on Linux with `GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF`
- ⏳ `gpu-metal` still pending on macOS

Step-by-step:

1. **Transcription trait.** Define a minimal `Transcriber` trait that takes `NormalizedAudio` and returns `Result<Transcript, TranscriptionError>`. Put it in a dedicated transcription crate or similarly narrow module. Keep it small: one method, typed errors, no backend-specific types leaking through. **Done.**

2. **whisper-rs adapter.** Implement the trait against `whisper-rs`. Handle model loading, context creation, and the transcription call path. Map whisper-rs errors into the domain `TranscriptionError` enum. Keep the pure trait boundary free of backend-specific types. **Done.**

3. **Model management and warmup.** Implement model download, local caching (`~/.config/ptt-transcriber/models/`), and startup warmup. The model should be loaded into memory at daemon startup, not on every transcription call. If the model file is missing at startup, the app should begin download and keep transcription unavailable until the model is ready. Log progress and surface download failures clearly. **Done for Linux CPU/CUDA/Vulkan paths.**

4. **GPU-aware configuration and capability selection.** Build for the appropriate acceleration paths per target (CUDA, Metal, Vulkan where supported), then probe at startup which compiled path is actually usable on the current machine. Expose accelerator preference, GPU device selection where supported, and CPU thread count in config. If GPU init fails, fall back to CPU silently with a log entry. CPU must always work; GPU is a performance path, not a functional gate. Config should allow the user to force CPU mode. **Implemented with startup capability reporting; Metal verification still pending.**

5. **CPU fallback verification.** Run the full transcription test suite on CPU-only builds (no GPU feature flags). Verify that every test passes without GPU, that fallback from failed GPU init works, and that representative CPU latency for typical 10-15s push-to-talk clips is measured and documented. **Partially complete.** CPU baseline and Linux GPU build validation are done; Metal/macOS verification and broader runtime fallback evidence remain.

Test focus:
- valid audio input produces a transcript
- backend failure maps to typed `TranscriptionError`
- blank or low-confidence output is handled explicitly
- model download failure surfaces clearly
- model cache hit/miss behavior
- GPU init failure falls back to CPU
- CPU-only build passes all tests
- forced CPU mode via config works

### Milestone 5 — output boundary

Purpose: make transcript delivery reliable before full daemon integration.

Status: **In progress.** The repo now includes:

- pure `ptt-output` delivery boundary
- typed delivery request/outcome/error model
- Linux X11 clipboard adapter via `arboard`
- Linux X11 paste adapter via `xdotool`
- fallback to clipboard-only delivery when paste triggering is unavailable

Current adapter posture:

- `xdotool` is accepted as the short-term Linux X11 bridge for MVP progress
- the planned follow-up direction is to move toward `enigo` as the native cross-platform delivery adapter once the current X11 step is fully settled

Suggested outputs:
- output mode abstraction
- clipboard fallback path
- typed delivery result model

Test focus:
- insertion success path
- insertion failure fallback
- blank transcript no-op behavior

### Milestone 6 — daemon orchestration

Purpose: connect hotkey, recording, transcription, and output into a single vertical slice.

Suggested outputs:
- orchestrator wiring
- platform adapter registration surface
- structured logging/events

Test focus:
- full press-to-delivery happy path with fakes
- transcription failure in the middle of a session
- delivery fallback without transcript loss

### Milestone 7 — platform verification pass

Purpose: validate the first end-to-end build on the supported MVP platforms.

Suggested outputs:
- platform smoke-test checklist
- known limitations list
- prioritized bug list from manual validation

Test focus:
- Windows smoke test
- macOS smoke test
- Linux X11 smoke test

## Implementation slices by dependency

These slices are intentionally ordered so each layer depends only on something already stabilized.

1. Config and typed settings
2. Core state machine
3. Recording session abstraction
4. Audio normalization contract
5. Transcription adapter
6. Output adapter
7. Orchestrator
8. Platform-specific adapters

## Stop/go review points

Before moving between milestones, we should confirm:

- the current slice has a clear test story,
- new behavior did not leak platform concerns into the core domain,
- the next slice does not require redesigning the previous one.

## Next implementation slice

The next task is to finish the remaining **Milestone 4 validation gap on macOS/Metal**, then move to **Milestone 5 — output boundary**.

The next task is to wire the output boundary into the app-level orchestration layer so completed transcripts can actually be delivered through the configured mode.
