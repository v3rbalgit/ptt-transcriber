# Testing strategy

## Testing goal

Keep the core behavior of `ptt-transcriber` verifiable without requiring live microphones, real global shortcuts, or an active desktop session for most of the test suite.

That means the bulk of confidence should come from tests around domain logic and adapter contracts, with platform-level smoke testing reserved for the outer layer.

## Test layers

### 1. Pure unit tests

Use pure unit tests for logic that should not depend on the operating system.

Primary candidates:
- config parsing and validation
- state machine transitions
- orchestration rules
- typed error mapping

These tests should run fast and form the default safety net during development.

### 2. Contract tests with fakes

Use fake implementations for recording, transcription, and output boundaries so the orchestrator can be exercised without real devices or external services.

Primary candidates:
- recording returns audio payloads with known shapes
- transcription backend returns success, blank, and error variants
- output adapter succeeds, fails, or falls back

These tests verify the seams between the core flow and the outer adapters.

### 3. Integration tests for end-to-end flow inside the process

Use in-process integration tests to validate the full press-to-delivery flow using fake adapters.

Primary candidates:
- press -> record -> transcribe -> deliver
- press -> record -> transcription failure
- press -> record -> delivery failure -> clipboard fallback

The goal is not device realism; it is orchestration confidence.

### 4. Manual platform smoke tests

Real OS integration must be validated manually at the edge because global hotkeys, microphone permissions, and text insertion depend on the runtime environment.

Required MVP smoke-test targets:
- Windows
- macOS
- Linux X11

For Linux X11 output delivery specifically:

- clipboard behavior is validated in-process with fake ports and a real adapter layer
- `xdotool` should be treated as an optional runtime dependency in manual testing
- missing `xdotool` must degrade to clipboard-only delivery rather than failing the whole flow
- the current `xdotool` path should be viewed as an X11-specific bridge; when `enigo` becomes the preferred cross-platform adapter, this test section should be updated to validate the native path directly

## Test matrix by slice

| Slice | Unit | Contract | Integration | Manual |
|---|---|---|---|---|
| Config | Yes | No | Limited | No |
| State machine | Yes | No | Yes | No |
| Recording session | Limited | Yes | Yes | Yes |
| Transcription adapter | Yes | Yes | Yes | Yes |
| Output adapter | Limited | Yes | Yes | Yes |
| Orchestrator | Yes | Yes | Yes | Yes |

## Acceptance checks for the first implementation passes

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
- blank output is treated explicitly rather than silently accepted
- model download failure surfaces as a typed error, not a panic
- model cache hit skips download; cache miss triggers download
- GPU initialization failure falls back to CPU silently with a log entry
- CPU-only build (no GPU feature flags) passes all transcription tests
- forced CPU mode via config disables GPU even when available
- low-confidence or empty transcript is returned as a distinct result, not swallowed

### Output delivery

- transcript insertion success is observable
- transcript insertion failure falls back to clipboard behavior
- fallback path preserves the transcript

## Transcription-slice test patterns

### Fake backend for contract tests

A `FakeTranscriber` implementing the `Transcriber` trait should cover:

- returns a fixed transcript for any valid input
- returns a typed error for configured failure cases
- returns blank/low-confidence for configured edge cases
- tracks call count for orchestrator verification

This fake lives in the test module and never touches `whisper-rs` or real model files.

### Model and config failure modes

Tests should cover:

- model file missing at startup (download path)
- model download network failure
- model file corrupted or wrong format
- config specifies nonexistent GPU device
- config forces CPU mode when GPU is available

These tests use a mock model loader that simulates each failure without hitting the network or filesystem.

### CPU-baseline verification

Every transcription test must pass on a CPU-only build (compiled without GPU feature flags). This is the required baseline. CI should run the test suite in CPU-only mode as the default gate.

### GPU-capability-aware testing

GPU tests are supplemental, not required for all environments:

- Run only when a compatible GPU and toolchain are available on the test machine.
- Verify that GPU path produces the same transcript as CPU path for identical input.
- Verify that GPU init failure triggers CPU fallback without data loss.
- Validate each backend in the environment that actually supports it:
  - CUDA on CUDA-capable Linux or Windows machines
  - Vulkan on Vulkan-capable Linux or Windows machines with a suitable `glslc`
  - Metal on macOS only

Current validated matrix for this repo:

- ✅ `cargo test`
- ✅ `cargo test -p ptt-transcription --no-default-features`
- ✅ `cargo test -p ptt-transcription --features gpu-cuda` with `CMAKE_CUDA_ARCHITECTURES=86-real`
- ✅ `cargo test -p ptt-transcription --features gpu-vulkan` with `GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF`
- ⏳ Metal validation pending on macOS

## Manual smoke-test outline

Each supported platform should eventually verify:

1. daemon starts cleanly
2. hotkey registers successfully
3. recording begins on press
4. recording ends on release
5. transcript is produced for a short spoken sample
6. transcript is delivered into a target app
7. delivery fallback works when direct insertion fails

## Quality bar for moving forward

We should not move to the next implementation slice until:

- the current slice has direct automated coverage where practical,
- failure behavior is explicit,
- manual validation needs are known in advance rather than discovered after the fact.
