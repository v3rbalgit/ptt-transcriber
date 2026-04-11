use ptt_config::AppConfig;
use ptt_core::{transition, PttAction, PttEvent, PttState};

fn main() {
    let config = AppConfig::default();
    let bootstrap = transition(PttState::Idle, PttEvent::HotkeyPressed);

    let action = match bootstrap.action {
        PttAction::StartRecording => "start-recording",
        PttAction::StopRecording => "stop-recording",
        PttAction::Noop => "noop",
    };

    println!(
        "ptt-transcriber bootstrap ready: hotkey={}, first-action={action}",
        config.hotkey.shortcut
    );
}
