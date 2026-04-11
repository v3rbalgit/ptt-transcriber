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

Suggested outputs:
- binary entrypoint for the daemon
- library crate(s) for domain and adapters
- config schema and startup wiring skeleton

Test focus:
- config parsing defaults and validation
- boot-time error surfaces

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

Purpose: add a single backend behind a stable interface.

Suggested outputs:
- transcription trait/interface
- one concrete backend implementation
- typed error mapping

Test focus:
- valid audio input path
- backend failure propagation
- blank/low-confidence response handling

### Milestone 5 — output boundary

Purpose: make transcript delivery reliable before full daemon integration.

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

## First code milestone recommendation

When we start coding, the first implementation task should be:

**config + push-to-talk state machine**, with tests, before any real microphone or hotkey integration.

That gives us a stable core loop to hang the OS-facing pieces on later.
