# Testing strategy

## Testing goal

Keep the core behavior of `ptt-transcriber` verifiable without requiring live microphones, real global shortcuts, or an active desktop session for most of the test suite.

The bulk of confidence comes from tests around domain logic and adapter contracts. Platform-level smoke testing is reserved for the outer layer.

## Test layers

### 1. Pure unit tests

Logic that should not depend on the operating system.

Primary candidates:
- config parsing and validation
- state machine transitions
- orchestration rules
- typed error mapping

These tests run fast and form the default safety net during development.

### 2. Contract tests with fakes

Fake implementations for recording, transcription, translation, and output boundaries so the orchestrator can be exercised without real devices or external services.

Primary candidates:
- recording returns audio payloads with known shapes
- transcription backend returns success, blank, and error variants
- translation receives the exact transcript and returns success or a typed error
- output adapter succeeds, fails, or falls back

These tests verify the seams between the core flow and the outer adapters.

### 3. Integration tests for end-to-end flow inside the process

In-process integration tests validate the full press-to-delivery flow using fake adapters.

Primary candidates:
- press -> record -> transcribe -> deliver
- press -> record -> transcription failure
- press -> record -> delivery failure -> clipboard fallback

The goal is orchestration confidence, not device realism.

### 4. Manual platform smoke tests

Real OS integration must be validated manually at the edge because global hotkeys, microphone permissions, and text insertion depend on the runtime environment.

Validated smoke-test targets:
- **Linux X11** -- the reference platform with full end-to-end validation, including the minimal Tauri tray shell
- **macOS** -- validated on Apple Silicon (M4) with Metal GPU, full pipeline working

Platforms with full daemon wiring but no smoke-test validation yet:
- Windows (hotkey, output, runtime builder, daemon thread all wired; not tested on real hardware)

## Test matrix by component

| Component | Unit | Contract | Integration | Manual |
|---|---|---|---|---|
| Config | Yes | No | Limited | No |
| State machine | Yes | No | Yes | No |
| Recording session | Limited | Yes | Yes | Yes |
| Transcription adapter | Yes | Yes | Yes | Yes |
| Translation adapter | Yes | Yes | Yes | Yes |
| Output adapter | Limited | Yes | Yes | Yes |
| Orchestrator | Yes | Yes | Yes | Yes |
| Hotkey adapter | Yes | Yes | Yes | Yes |
| Daemon loop | Limited | Yes | Yes | Yes |
| Tray shell | Yes | Yes | Yes | Yes |
| Settings window | Limited | Yes | Yes | Yes |
| Recording indicator | Limited | Yes | Yes | Yes |

## Current test coverage

The workspace has tests across all six library crates and the app layer:

- **ptt-config**: config parsing, defaults, validation, TOML loading
- **ptt-core**: state machine transitions, duplicate press suppression, failure transitions
- **ptt-audio**: recording session lifecycle, normalization contract, format validation
- **ptt-transcription**: trait behavior, error mapping, model readiness, GPU capability reporting
- **ptt-translation**: language tokens, model readiness/integrity, partial-download cleanup, typed failures
- **ptt-output**: OutputSink trait, delivery request/outcome, error surfaces
- **app orchestrator**: press/release flow with fakes, recording failure, transcription failure, delivery failure, stop failure
- **app runtime**: transcribe/translate/deliver order, exact transcript handoff, failure propagation, direct delivery
- **app output**: config-to-request mapping, sink forwarding, failure propagation

## Acceptance checks by component

### State machine

- a second press while already recording is ignored
- release without active recording does not corrupt state
- repeated sessions do not leak previous session state

### Recording session

- session start and stop are explicit
- empty or invalid audio surfaces as a typed failure
- normalized output contract is stable

### Transcription

- a valid audio buffer yields a transcript or a typed backend error
- selected or auto-detected source language is attached to the transcript
- blank output is treated explicitly rather than silently accepted
- model download failure surfaces as a typed error, not a panic
- model cache hit skips download; cache miss triggers download
- GPU initialization failure falls back to CPU silently with a log entry
- CPU-only build (no GPU feature flags) passes all transcription tests
- forced CPU mode via config disables GPU even when available
- low-confidence or empty transcript is returned as a distinct result, not swallowed

### Translation

- translation is a separate stage after source-language transcription
- the translator receives exactly the text returned by the transcriber
- invalid or unsupported source/target languages fail with typed errors
- same-language source and target preserve the exact transcript
- each cached artifact must match its pinned byte count and SHA-256
- interrupted `.part` files are removed before a retry
- translation failure stops before output delivery
- a real Slovak-to-English model smoke test produces coherent English locally

### Output delivery

- transcript insertion success is observable
- transcript insertion failure falls back to clipboard behavior
- fallback path preserves the transcript
- clipboard restore works after delivery

### Hotkey adapter

- fake adapter produces correct press/release event sequence
- duplicate press suppression works through the real adapter
- hotkey registration failure is a startup error
- release event arrives even if the key is held for a long time

### Daemon loop

- loop processes multiple press/release cycles without state corruption
- error in one cycle does not prevent the next cycle
- shutdown is clean (no orphaned recording sessions)

## Transcription test patterns

### Fake backend for contract tests

A `FakeTranscriber` implementing the `Transcriber` trait covers:

- returns a fixed transcript for any valid input
- returns a typed error for configured failure cases
- returns blank/low-confidence for configured edge cases
- tracks call count for orchestrator verification

This fake lives in the test module and never touches `whisper-rs` or real model files.

### Fake translator for contract tests

A `Translator` fake records the input transcript and returns deterministic target text. The runtime assertion compares the captured input to the transcriber's exact output, which protects the architectural reason for this backend: translated output must be derived from the visible source transcript rather than a second speech decode.

### Model and config failure modes

Tests cover:

- model file missing at startup (download path)
- model download network failure
- model file corrupted or wrong format
- config specifies nonexistent GPU device
- config forces CPU mode when GPU is available

These tests use a mock model loader that simulates each failure without hitting the network or filesystem.

### CPU-baseline verification

Every transcription test must pass on a CPU-only build (compiled without GPU feature flags). This is the required baseline. CI runs the test suite in CPU-only mode as the default gate.

### GPU-capability-aware testing

GPU tests are supplemental, not required for all environments:

- Run only when a compatible GPU and toolchain are available on the test machine.
- Verify that GPU path produces the same transcript as CPU path for identical input.
- Verify that GPU init failure triggers CPU fallback without data loss.
- Validate each backend in the environment that actually supports it:
  - CUDA on CUDA-capable Linux or Windows machines
  - Vulkan on Vulkan-capable Linux or Windows machines with a suitable `glslc`
  - Metal on macOS only

Current validated matrix:

- `cargo test`
- `cargo test -p ptt-transcription --no-default-features`
- `cargo test -p ptt-transcription --features gpu-cuda` with `CMAKE_CUDA_ARCHITECTURES=86-real`
- `cargo test -p ptt-transcription --features gpu-vulkan` with `GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF`
- `cargo test -p ptt-transcription --features gpu-metal` on macOS (validated on Apple Silicon M4)
- `cargo run -p ptt-translation --example translate -- sk en "<text>"` on macOS with the pinned M2M100 int8 bundle

## Linux X11 output delivery testing

- clipboard behavior is validated in-process with fake ports and a real adapter layer
- enigo is the expected Linux X11 injection path in manual testing
- clipboard-only mode remains a deliberate explicit mode, not a missing-tool fallback
- the same output contract tests cover both direct injection and clipboard-only delivery

## Manual smoke-test outline

Each supported platform should eventually verify:

1. daemon starts cleanly
2. hotkey registers successfully
3. recording begins on press
4. recording ends on release
5. transcript is produced for a short spoken sample
6. transcript or enabled translation is delivered into a target app
7. delivery fallback works when direct insertion fails

Linux X11 and macOS can run all seven steps. Both have a working minimal Tauri shell included in smoke checks. Windows has full daemon wiring but has not been smoke-tested on real hardware.

## UX layer verification (current shell + upcoming richer phases)

The Tauri 2.x shell already provides the first UI surface on top of the daemon core. The testing strategy for the shell layers follows the same pattern: contract tests with fakes for the bridge logic, integration tests for the wiring, and manual smoke checks for platform-specific behavior.

### Tray and menu actions

Contract tests verify that menu actions produce the correct orchestrator events:

- "start recording" menu item sends `PttEvent::HotkeyPressed`
- "stop recording" menu item sends `PttEvent::HotkeyReleased`
- "quit" menu item sets the shutdown flag
- menu actions produce the same orchestrator outcomes as real hotkey events

Current smoke checks:

- tray icon appears after daemon startup
- clicking the tray icon shows the menu
- tray menu shows startup state and quit action
- tray icon changes across startup/recording/processing/error states
- quit action exits cleanly
- second instance is rejected

Future smoke checks:

- richer menu items are enabled/disabled based on current state
- daemon loop continues running if the tray process crashes

### State-to-indicator mapping

Contract tests verify the mapping from daemon runtime status to the visual indicator:

- `Idle` maps to idle icon/tooltip
- `Recording` maps to recording icon/tooltip
- `Transcribing` maps to transcribing indicator
- `Delivering` maps to delivering indicator
- `Error` maps to error indicator

The pure `ptt-core::PttState` still only models `Idle` and `Recording`. The richer UI-facing phases come from the app/runtime layer rather than the core state machine crate.

Manual smoke checks:

- indicator appears promptly on recording start
- indicator disappears on recording end
- indicator does not steal focus or interfere with text injection

### Settings sync

Contract tests verify that settings changes are written to the config file:

- saving settings writes valid TOML
- invalid input is rejected before writing
- config file round-trips correctly

Manual smoke checks:

- settings window opens from tray menu
- current config values are displayed correctly
- captured hotkey input records the intended shortcut
- model preset and language values round-trip through the settings window
- auto-detect language can be selected and saved
- saving settings persists across daemon restarts
- closing the settings window does not stop the daemon
- Help / About shows the current configured hotkey

### Platform smoke-test checklist (for parity validation)

When Windows reaches the smoke-test phase, it verifies the same seven steps:

1. daemon starts cleanly
2. hotkey registers successfully
3. recording begins on press
4. recording ends on release
5. transcript is produced for a short spoken sample
6. transcript or enabled translation is delivered into a target app
7. delivery fallback works when direct insertion fails

Plus platform-specific checks:

- macOS: accessibility permission prompt appears and is handled ✅
- macOS: Metal GPU path produces correct transcripts ✅
- Windows: CUDA/Vulkan GPU paths produce correct transcripts
- All: tray icon appears and menu actions work

## Quality bar for moving forward

Do not move to the next implementation phase until:

- the current phase has direct automated coverage where practical
- failure behavior is explicit
- manual validation needs are known in advance rather than discovered after the fact
- docs reflect what was actually delivered
