# Product scope

## Product goal

Build a reliable push-to-talk transcription daemon that helps with LLM prompting, note capture, article drafting, and general writing without forcing the user into a dedicated editor.

The product should feel like a background utility: hold a shortcut, speak, release, and get text where you were already working. The long-term shape is a production tray application with a clean daemon core.

## Core user flow

1. The daemon is running.
2. The user holds the configured global shortcut.
3. Audio capture starts from the selected microphone.
4. Audio capture stops when the user releases the shortcut.
5. The captured audio is normalized and transcribed.
6. The final text is inserted into the active app or copied to the clipboard if insertion fails.

## Current state of the flow

All six steps work on Linux X11. The daemon starts, registers a global hotkey via `global-hotkey`, drives the push-to-talk state machine, records audio with CPAL, transcribes with `whisper-rs`, and delivers text via enigo (native injection) or arboard (clipboard-only mode). The full pipeline is tested with fakes around every adapter seam and runs end-to-end in the binary.

## Target platforms

- **Linux X11** -- daily-driver target, full adapter wiring exists (hotkey, recording, transcription, output, daemon loop)
- **macOS** -- later parity work (no output adapter, Metal validation pending)
- **Windows** -- later parity work (no output adapter)
- **Wayland** -- excluded for now; both hotkey capture and synthetic input are harder there

## Explicit non-goals

- Linux Wayland support
- Live partial/streaming transcripts
- Hosted API transcription (local-first only for now)
- Multiple simultaneous transcription backends
- App-specific paste strategies for terminals and niche editors
- Rich GUI settings surface before the core loop is stable

## In scope

- One configurable global push-to-talk shortcut
- One selected microphone with fallback to system default
- One transcription backend: local-first `whisper-rs`
- GPU acceleration as a first-class path where available, with CPU as the required baseline
- Clipboard fallback when text insertion fails
- Configuration and control surfaces that are simple and inspectable
- Clear error reporting for microphone, permission, hotkey, and insertion failures
- System tray as the primary control surface (after the daemon loop stabilizes)

## Product principles

### Reliability over cleverness

Batch transcription on key release over more complex streaming behavior. Predictable beats fancy.

### Background-first UX

The tool integrates into the user's existing workflow rather than forcing a new text surface.

### Recoverable failure modes

If automatic insertion fails, the transcript must still be recoverable. Clipboard fallback is the default safety net.

### Tight scope

Excluding Wayland and other advanced cases is a deliberate product decision to keep the daemon shippable. The adapter boundaries are designed so these can be added later without reshaping the core.

### Linux-first, then parity

Linux X11 is the reference implementation. macOS and Windows reach parity after the Linux daemon is stable and the tray shell exists. This is not a cross-platform-from-day-one project; it is a Linux daemon that grows platform support over time.

## Acceptance signals for the production daemon

The daemon is ready for daily use when:

- The push-to-talk state machine is deterministic under real input. ✅
- The hotkey adapter produces correct events from a global shortcut. ✅
- The daemon loop stays alive across multiple sessions and recovers from failures. ✅
- Text injection works natively (enigo) with clipboard fallback. ✅ (injection works; clipboard fallback is a planned next step)
- Structured logging makes failures diagnosable.
- The tray icon reflects daemon state and provides basic control.

The daemon is ready for broader distribution when:

- macOS and Windows reach functional parity with Linux X11.
- Installable artifacts exist for all target platforms.
- CI catches regressions before merge.
