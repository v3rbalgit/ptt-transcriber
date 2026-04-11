use crate::state::PttState;

/// Domain events emitted by future hotkey adapters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PttEvent {
    HotkeyPressed,
    HotkeyReleased,
}

/// Domain actions requested by the state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PttAction {
    StartRecording,
    StopRecording,
    Noop,
}

/// Pure transition result containing the next state and requested action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transition {
    pub next_state: PttState,
    pub action: PttAction,
}

/// Applies a single event to the current state.
///
/// Keeping this function pure makes the first slice easy to test and ensures
/// later adapter work cannot hide bugs in the core press/release logic.
pub fn transition(state: PttState, event: PttEvent) -> Transition {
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
