use crate::state::PttState;

/// Domain events emitted by the app's hotkey adapter.
///
/// The adapter is responsible for translating OS-level key notifications into
/// these two values; the core never touches platform APIs directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PttEvent {
    /// The configured hotkey transitioned from up to down.
    HotkeyPressed,
    /// The configured hotkey transitioned from down to up.
    HotkeyReleased,
}

/// Domain actions requested by the state machine.
///
/// Callers must drive the corresponding adapter side-effect after every
/// transition that returns a non-`Noop` action; ignoring an action will leave
/// the recorder and state machine out of sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PttAction {
    /// Instruct the audio adapter to begin capturing samples.
    StartRecording,
    /// Instruct the audio adapter to stop capturing and flush the buffer.
    StopRecording,
    /// No side-effect is required; the event was redundant for the current state.
    Noop,
}

/// Pure transition result containing the next state and requested action.
///
/// Both fields are always populated; callers should apply `action` before
/// storing `next_state` so the recorder and state never disagree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transition {
    /// The state the machine should move to after this event.
    pub next_state: PttState,
    /// The side-effect the caller must perform as a result of the transition.
    pub action: PttAction,
}

/// Applies a single event to the current state.
///
/// Keeping this function pure ensures adapter work cannot hide bugs in the core
/// press/release logic.
pub const fn transition(state: PttState, event: PttEvent) -> Transition {
    match (state, event) {
        (PttState::Idle, PttEvent::HotkeyPressed) => Transition {
            next_state: PttState::Recording,
            action: PttAction::StartRecording,
        },
        (PttState::Recording, PttEvent::HotkeyReleased) => Transition {
            next_state: PttState::Idle,
            action: PttAction::StopRecording,
        },
        (current_state, _) => Transition {
            next_state: current_state,
            action: PttAction::Noop,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_is_idle() {
        assert_eq!(PttState::default(), PttState::Idle);
    }

    #[test]
    fn press_from_idle_starts_recording() {
        let result = transition(PttState::Idle, PttEvent::HotkeyPressed);

        assert_eq!(
            result,
            Transition {
                next_state: PttState::Recording,
                action: PttAction::StartRecording,
            }
        );
    }

    #[test]
    fn second_press_while_recording_is_ignored() {
        let result = transition(PttState::Recording, PttEvent::HotkeyPressed);

        assert_eq!(
            result,
            Transition {
                next_state: PttState::Recording,
                action: PttAction::Noop,
            }
        );
    }

    #[test]
    fn release_while_recording_stops_recording() {
        let result = transition(PttState::Recording, PttEvent::HotkeyReleased);

        assert_eq!(
            result,
            Transition {
                next_state: PttState::Idle,
                action: PttAction::StopRecording,
            }
        );
    }

    #[test]
    fn release_while_idle_is_ignored() {
        let result = transition(PttState::Idle, PttEvent::HotkeyReleased);

        assert_eq!(
            result,
            Transition {
                next_state: PttState::Idle,
                action: PttAction::Noop,
            }
        );
    }

    #[test]
    fn two_recording_cycles_reset_cleanly() {
        let first_press = transition(PttState::Idle, PttEvent::HotkeyPressed);
        let first_release = transition(first_press.next_state, PttEvent::HotkeyReleased);
        let second_press = transition(first_release.next_state, PttEvent::HotkeyPressed);
        let second_release = transition(second_press.next_state, PttEvent::HotkeyReleased);

        assert_eq!(first_press.action, PttAction::StartRecording);
        assert_eq!(first_release.action, PttAction::StopRecording);
        assert_eq!(second_press.action, PttAction::StartRecording);
        assert_eq!(second_release.action, PttAction::StopRecording);
        assert_eq!(second_release.next_state, PttState::Idle);
    }
}
