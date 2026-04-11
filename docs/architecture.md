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

Accepts prepared audio and returns either a transcript or a typed failure. The daemon should not care whether the backend is local or remote.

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
- Backend-specific optimization work

Those can all be layered later if the initial daemon and adapter boundaries stay clean.
