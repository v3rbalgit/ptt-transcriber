# Implementation plan

## Goal

Shape `ptt-transcriber` into a production-grade tray-first application by adding a Tauri 2.x shell around the existing daemon core, then validating platform parity and shipping installable artifacts.

The daemon core is complete: config, state machine, audio, transcription, output, orchestrator, daemon loop, structured logging, hotkey adapters, and a minimal Tauri tray shell all exist and run end-to-end on Linux X11. The remaining work is richer UX, platform parity validation, and release hardening.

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

### Phase 3 -- enigo migration on Linux X11

Replaced the old subprocess bridge with native text injection via enigo. Startup fails clearly if enigo injection cannot initialize in the current X11 session. Clipboard-only remains an explicit mode.

### Phase 4 -- real hotkey adapter

`HotkeyAdapter` trait emits `PttEvent::HotkeyPressed` and `PttEvent::HotkeyReleased`. Linux X11 implementation via `global-hotkey` with X11 session validation. macOS and Windows implementations via `global-hotkey` (code exists, not yet smoke-tested). Hotkey registration at startup with clear failure if the shortcut is taken. Config-driven shortcut selection.

### Phase 5 -- long-lived daemon loop

Main event loop: hotkey events -> orchestrator -> recording -> transcription -> delivery. Graceful shutdown on SIGINT/SIGTERM via `signal-hook`. Error recovery: failed transcription or delivery does not kill the loop. Startup sequence: config -> logging -> model readiness -> hotkey registration -> output adapter -> tray -> loop.

### Phase 6 -- structured logging and failure UX

Structured logging via `tracing` throughout the pipeline. Three modes: console, dual (console + rolling file), and off. Startup banner: execution path (CPU/GPU), model status, hotkey binding, output mode. Transcription failure: log with enough context to diagnose (audio duration, model path, error). Delivery failure: log the fallback path taken. User-facing error messages that suggest remediation.

### Phase 7 -- Tauri 2.x bootstrap

Purpose: wrap the daemon core in a minimal tray-first desktop shell.

Delivered:
- Tauri 2.x app shell inside `apps/ptt-transcriber`
- hidden main window with tray/menu-bar entry point
- status label + quit menu in the tray
- single-instance enforcement via `tauri-plugin-single-instance`
- daemon startup status propagated to the tray shell
- Linux X11 build verified locally with the required GTK/WebKit packages installed

Known limitations in this phase:
- no recording overlay yet
- macOS shell path intentionally degrades until main-thread-only daemon startup is refactored
- Windows shell compiles in code but still needs smoke testing

### Phase 8 -- capture and transcription polish

Purpose: make the Linux X11 daily-driver path reliable enough for real use before building richer UX.

Delivered:
- corrected default Whisper model artifact and SHA
- explicit short-dictation Whisper tuning (English, no context, no timestamps, relaxed thresholds)
- tolerance/clamp for small real-world capture overshoot
- first-chunk grace and post-release tail in the recorder
- warmed CPAL capture stream with bounded pre-roll seeding each session

Open questions after this phase:
- whether one more lightweight capture cleanup is needed before considering a stronger model baseline
- whether the warmed pre-roll should become configurable instead of hard-coded

### Phase 9 -- shell usability polish

Purpose: make the tray shell feel like a real daily-driver app instead of a raw wrapper.

Delivered:
- tray icon states for initializing, ready, recording, processing, and error
- Help / About window with live hotkey display and version text
- tray actions for Help / About and opening the config folder
- dedicated settings window launched from the tray menu
- restart-required settings save flow backed by typed config persistence
- captured hotkey input in the settings window instead of freeform text entry
- capability controls for model preset, language, and hardware-aware auto model selection

Known limitations in this phase:
- Help / About and Settings are still intentionally lightweight HTML/JS surfaces
- settings do not hot-reload the daemon; restart is still required
- advanced settings (log level, input device selection, deeper diagnostics) remain out of scope

## Forward-looking phases

These phases are locked in order. Each depends on the previous one being stable before starting.

The daemon core is the source of truth. The Tauri 2.x shell wraps it as a tray-first UX surface. The daemon loop, orchestrator, and adapter boundaries do not change; the shell adds visibility and control on top.

### Phase 10 -- tray/menu state bridge

Purpose: connect the Tauri tray menu to the daemon core so menu actions produce orchestrator events and state changes update the tray.

Deliverables:
- Tray menu items: status indicator, start/stop recording toggle, quit
- State-to-indicator mapping: idle, recording, transcribing, error
- Menu actions send events to the orchestrator (same `PttEvent` types as hotkey)
- Tray tooltip updates with current state
- The hotkey path and the tray menu path produce identical orchestrator outcomes

Test focus:
- Menu "start recording" produces the same orchestrator outcome as a hotkey press
- State transitions update the tray icon and tooltip
- Menu actions do not block the daemon loop
- Error state is visible in the tray

### Phase 11 -- status indicator and recording overlay

Purpose: make the recording state visible beyond the tray icon.

Deliverables:
- Visual recording indicator: a small always-on-top floating overlay or tray icon pulse during recording
- State-to-indicator mapping covers: idle, recording, transcribing, delivering, error
- Indicator appears on recording start and disappears on recording end
- Indicator does not steal focus or interfere with text injection

Test focus:
- Indicator appears when recording starts
- Indicator disappears when recording ends
- Indicator does not block text injection into the target app
- State transitions are reflected promptly

### Phase 12 -- optional audio cues

Purpose: add optional audio feedback for recording start and stop.

Deliverables:
- Short beep or tone on recording start
- Short beep or tone on recording stop
- Audio cues are off by default; enabled via config or settings window
- Audio cues use a minimal sound backend (e.g., `rodio` or system bell)

Test focus:
- Audio cue plays on recording start when enabled
- Audio cue plays on recording stop when enabled
- No audio cue when disabled
- Audio cue does not interfere with microphone capture

### Phase 13 -- platform parity validation

Purpose: validate that macOS and Windows adapters work on real hardware.

Deliverables:
- macOS: smoke-test the full pipeline (hotkey, recording, transcription, output, tray)
- macOS: validate Metal GPU path
- macOS: verify accessibility permission handling
- Windows: smoke-test the full pipeline (hotkey, recording, transcription, output, tray)
- Windows: verify CUDA/Vulkan GPU paths
- Document any platform-specific workarounds or known issues

Test focus:
- Each platform passes its smoke-test checklist (7 steps from testing-strategy.md)
- Adapter failures surface through the same domain error types
- Orchestrator behavior is identical across platforms

### Phase 14 -- packaging and release hardening

Purpose: produce installable artifacts and harden the release process.

Deliverables:
- Linux: AppImage and/or deb package
- macOS: .dmg or .app bundle
- Windows: installer or portable binary
- CI pipeline: build matrix, automated tests, artifact publishing
- Version tagging and changelog

Test focus:
- Installed binary starts and runs without manual setup beyond model download
- CI catches regressions before merge
- Release artifacts are reproducible

## Stop/go review points

Before moving between phases, confirm:

- the current phase has a clear test story
- new behavior did not leak platform concerns into the core domain
- the next phase does not require redesigning the previous one
- docs are updated to reflect what was actually delivered

## Dependency order

The phases are ordered so each one depends only on something already stabilized:

1. Docs re-baseline (no code dependency) -- done
2. Output boundary redesign (depends on existing output trait) -- done
3. Enigo migration (depends on clean adapter surface from phase 2) -- done
4. Hotkey adapter (depends on orchestrator accepting PttEvent) -- done
5. Daemon loop (depends on hotkey adapter producing real events) -- done
6. Structured logging (depends on daemon loop running) -- done
7. Tauri bootstrap (depends on stable daemon core) -- done
8. Capture and transcription polish (depends on real-world Linux testing) -- done
9. Shell usability polish (depends on stable Linux shell + capture path) -- done
10. Tray/menu state bridge (depends on shell polish)
11. Status indicator/overlay (depends on tray/menu bridge)
12. Optional audio cues (depends on status indicator)
13. Platform parity validation (depends on stable shell + Linux UX)
14. Packaging (depends on all platforms validated)
