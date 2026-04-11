use ptt_config::AppConfig;
use ptt_core::{transition, PttAction, PttEvent, PttState};

#[cfg(feature = "whisper-backend")]
fn main() {
    let config = AppConfig::default();
    config
        .validate()
        .expect("default configuration should be valid");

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

    let runtime = tokio::runtime::Runtime::new().expect("failed to start async runtime");
    runtime.block_on(ensure_model_ready(&config.transcription));
}

#[cfg(not(feature = "whisper-backend"))]
fn main() {
    let config = AppConfig::default();
    config
        .validate()
        .expect("default configuration should be valid");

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

    println!("whisper backend not enabled; skipping model readiness check");
}

#[cfg(feature = "whisper-backend")]
async fn ensure_model_ready(config: &ptt_config::TranscriptionConfig) {
    use ptt_transcription::{ModelReadiness, WhisperModelManager};

    let manager = WhisperModelManager::new(config);
    match manager.probe() {
        ModelReadiness::Ready { path } => {
            println!("transcription model ready: {}", path.display());
        }
        ModelReadiness::Missing { path, .. } | ModelReadiness::Corrupted { path, .. } => {
            println!(
                "transcription model not ready at {}; downloading...",
                path.display()
            );
            match manager.ensure_downloaded().await {
                Ok(final_path) => {
                    println!("transcription model downloaded: {}", final_path.display());
                }
                Err(error) => {
                    eprintln!("transcription model download failed: {error}");
                    eprintln!("transcription will be unavailable until the model is acquired");
                }
            }
        }
    }
}
