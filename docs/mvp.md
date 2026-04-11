# MVP scope

## Product goal

Build a reliable push-to-talk transcription tool that helps with LLM prompting, note capture, article drafting, and general writing without forcing the user into a dedicated editor.

The product should feel like a background utility rather than a destination app: hold a shortcut, speak, release, and get text where you were already working.

## Core user flow

1. The daemon is running.
2. The user holds the configured global shortcut.
3. Audio capture starts from the selected microphone.
4. Audio capture stops when the user releases the shortcut.
5. The captured audio is normalized and transcribed.
6. The final text is inserted into the active app or copied to the clipboard if insertion fails.

## MVP platforms

- Windows
- macOS
- Linux X11

## Explicit MVP non-goals

- Linux Wayland support
- Live partial/streaming transcripts
- Hosted API transcription (local-first only for MVP)
- Multiple simultaneous transcription backends
- App-specific paste strategies for terminals and niche editors
- Rich GUI settings surface before the core loop is stable

## In scope

- One configurable global push-to-talk shortcut
- One selected microphone with fallback to system default if needed
- One transcription backend for the first usable build: local-first `whisper-rs`
- GPU acceleration as a first-class path where available, with CPU as the required baseline
- Clipboard fallback when text insertion fails
- Configuration and control surfaces that are simple and inspectable
- Clear error reporting for microphone, permission, hotkey, and insertion failures

## Product principles

### Reliability over cleverness

The first version should prefer predictable batch transcription on key release over more complex streaming behavior.

### Background-first UX

The tool should integrate into the user's existing workflow rather than forcing a new text surface.

### Recoverable failure modes

If automatic insertion fails, the transcript must still be recoverable, with clipboard fallback as the default safety net.

### Tight scope

Excluding Wayland and other advanced cases is a deliberate product decision to keep the first version shippable.

## MVP acceptance signals

We should consider the MVP ready for code once the implementation can satisfy these outcomes:

- The push-to-talk state machine is deterministic.
- The microphone lifecycle is explicit and testable.
- The transcription boundary can be replaced without changing the daemon orchestration flow.
- Output insertion failures do not lose the transcript.
- Platform-specific concerns are isolated behind adapters instead of leaking into the core flow.
