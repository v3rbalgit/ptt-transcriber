# Implementation plan

## Goal

Shape `ptt-transcriber` into a production-grade Linux-first daemon, then a tray application, by replacing tactical bridges with proper adapters in a locked sequence of testable slices.

The project has passed the initial MVP scaffolding phase. The core pipeline (config, state machine, audio, transcription, output, orchestrator) is wired end to end on Linux X11 with fake-based test coverage. The remaining work is production shaping: native injection, real hotkey capture, a long-lived daemon loop, structured logging, a tray shell, platform parity, and packaging.

## Completed work

### Milestone 0 -- docs-first repository

Repository initialized, core planning docs written, scope boundaries explicit.

### Milestone 1 -- workspace bootstrap and domain skeleton

Workspace, binary entrypoint, `ptt-config`, `ptt-core`, `ptt-audio` implemented. Config schema, state machine, recording session boundary, and normalized audio contract all in place.

### Milestone 2 -- push-to-talk state machine

State model with press/release event handling, session lifecycle rules, duplicate press suppression, and failure transitions. Fully tested.

### Milestone 3 -- recording session boundary

Audio capture abstraction, sample collection contract, normalized audio handoff type, and CPAL recorder.

### Milestone 4 -- transcription boundary

`Transcriber` trait, `whisper-rs` backend, model download/caching, GPU-aware capability reporting. CPU baseline required and validated on Linux. CUDA and Vulkan validated with explicit build overrides. Metal validation pending on macOS.

### Milestone 5 -- output boundary

`OutputSink` trait, delivery request/outcome model, Linux X11 clipboard adapter (arboard), and Linux X11 native injection via enigo.

### Milestone 6 -- daemon orchestration

App-level orchestrator (`AppOrchestrator<T, S, R>`), runtime bridge (`AppRuntime<T, S>`), output wrapper (`AppOutput<S>`), Linux X11 hotkey adapter, and long-lived daemon loop. All tested with fakes around the main seams.

### Phase 1 -- documentation re-baseline

All docs updated to reflect the current codebase. Stale planned-feature markers removed. Linux X11 as the daily-driver target. The locked phase sequence is the contract for future work.

### Phase 2 -- output boundary redesign for native injection path

`OutputSink` trait and `DeliveryMode` enum reviewed and confirmed compatible with enigo. `TextInjectionFailure` extended with a `PermissionDenied` variant (distinct from `Unavailable`) so that X11/accessibility permission failures at injector init time produce an actionable error. `NewConError::NoPermission` from enigo is mapped to `PermissionDenied`; all other init failures map to `Unavailable`. Error surfaces are distinct for injection vs. clipboard failures. The adapter surface does not leak into the app layer. 102 tests passing, zero clippy warnings.

## Production-shaping phases

These phases are locked in order. Each depends on the previous one being stable before starting.

### Phase 1 -- documentation re-baseline

Purpose: align all docs with the current codebase reality and the production-shaping framing before making more code changes.

Deliverables:
- all docs reflect what exists vs. what is planned
- no stale "next slice" pointers
- Linux X11 as the daily-driver target, macOS/Windows as later parity
- the locked phase sequence is the contract for future work

Exit criteria:
- docs are internally consistent
- no claim of features that do not exist (hotkey, tray, cross-platform parity)
- historical constraints preserved (Wayland excluded, batch on release, local-first, CPU baseline)

### Phase 2 -- output boundary redesign for native injection path

Already complete. See completed work section above.

### Phase 3 -- enigo migration on Linux X11

Purpose: replace the old subprocess bridge with native text injection via enigo.

Deliverables:
- enigo-based `OutputSink` implementation for Linux X11
- startup fails clearly if enigo injection cannot initialize in the current X11 session
- clipboard-only remains an explicit mode

Test focus:
- enigo adapter delivers text without spawning subprocesses
- injection failures surface clearly

### Phase 4 -- real hotkey adapter

Purpose: replace the env-driven smoke paths with a real global hotkey source that feeds `PttEvent` values into the orchestrator.

Deliverables:
- `HotkeyAdapter` trait emits `PttEvent::HotkeyPressed` and `PttEvent::HotkeyReleased`
- Linux X11 implementation via `global-hotkey`
- hotkey registration at startup with clear failure if the shortcut is taken
- config-driven shortcut selection

Test focus:
- fake hotkey adapter produces correct event sequence
- duplicate press suppression works through the real adapter
- hotkey registration failure is a startup error, not a runtime surprise
- release event arrives even if the key is held for a long time

### Phase 5 -- long-lived daemon loop

Purpose: replace the run-once-and-exit binary with a proper event loop that stays alive and responds to hotkey events indefinitely.

Deliverables:
- main event loop: hotkey events -> orchestrator -> recording -> transcription -> delivery
- graceful shutdown on SIGINT/SIGTERM
- error recovery: failed transcription or delivery does not kill the loop
- startup sequence: config -> model readiness -> hotkey registration -> output adapter -> loop

Test focus:
- loop processes multiple press/release cycles without state corruption
- error in one cycle does not prevent the next cycle
- shutdown is clean (no orphaned recording sessions)

### Phase 6 -- structured logging and failure UX

Purpose: make the daemon observable and its failures actionable for users.

Deliverables:
- structured logging via `tracing` or `log` throughout the pipeline
- startup banner: execution path (CPU/GPU), model status, hotkey binding, output mode
- transcription failure: log with enough context to diagnose (audio duration, model path, error)
- delivery failure: log the fallback path taken
- user-facing error messages that suggest remediation (check X11/accessibility session, verify model download, inspect audio device availability)

Test focus:
- log output is parseable and contains required fields
- startup banner is accurate for CPU-only and GPU builds
- failure messages do not leak internal implementation details

### Phase 7 -- tray shell

Purpose: add a system tray icon as the primary control surface.

Deliverables:
- tray icon with status indicator (idle, recording, error)
- tray menu: start/stop recording, open config, show status, quit
- tray integration does not block the daemon loop
- tray works on Linux X11 (likely via `ksni` or `tray-icon`)

Test focus:
- tray icon appears after daemon startup
- menu actions produce the correct orchestrator events
- daemon loop continues running if the tray process crashes

### Phase 8 -- platform parity work

Purpose: bring macOS and Windows up to the same functional level as Linux X11.

Deliverables:
- macOS: enigo output adapter, accessibility permission handling, Metal GPU validation
- Windows: enigo output adapter, hotkey adapter, SendInput integration
- platform-specific smoke tests for each

Test focus:
- each platform passes its smoke-test checklist
- adapter failures are platform-specific but surface through the same domain error types
- orchestrator behavior is identical across platforms (same state machine, same fallback logic)

### Phase 9 -- packaging and release hardening

Purpose: produce installable artifacts and harden the release process.

Deliverables:
- Linux: AppImage and/or deb package
- macOS: .dmg or .app bundle
- Windows: installer or portable binary
- CI pipeline: build matrix, automated tests, artifact publishing
- version tagging and changelog

Test focus:
- installed binary starts and runs without manual setup beyond model download
- CI catches regressions before merge
- release artifacts are reproducible

## Stop/go review points

Before moving between phases, confirm:

- the current phase has a clear test story
- new behavior did not leak platform concerns into the core domain
- the next phase does not require redesigning the previous one
- docs are updated to reflect what was actually delivered

## Dependency order

The phases are ordered so each one depends only on something already stabilized:

1. Docs re-baseline (no code dependency)
2. Output boundary redesign (depends on existing output trait)
3. Enigo migration (depends on clean adapter surface from phase 2)
4. Hotkey adapter (depends on orchestrator accepting PttEvent, which it already does)
5. Daemon loop (depends on hotkey adapter producing real events)
6. Structured logging (depends on daemon loop running)
7. Tray shell (depends on daemon loop and logging)
8. Platform parity (depends on Linux X11 being the reference implementation)
9. Packaging (depends on all platforms working)
