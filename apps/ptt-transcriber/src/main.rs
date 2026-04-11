use ptt_config::AppConfig;
use ptt_core::{PttAction, PttEvent, PttState, transition};
#[cfg(feature = "whisper-backend")]
use ptt_transcription::{
    BackendCapabilityReport, EffectiveExecution, ModelReadiness, WhisperModelManager, WhisperTranscriber,
};

#[cfg(feature = "whisper-backend")]
fn main() {
    let config = AppConfig::default();
    config.validate().expect("default configuration should be valid");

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
    config.validate().expect("default configuration should be valid");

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
    let manager = WhisperModelManager::new(config);
    match manager.probe() {
        ModelReadiness::Ready { path } => {
            let capability_report = manager.capability_report(config.gpu.preference);
            report_execution_path(&capability_report);
            println!("transcription model ready: {}", path.display());
        }
        ModelReadiness::Missing { path, .. } | ModelReadiness::Corrupted { path, .. } => {
            println!("transcription model not ready at {}; downloading...", path.display());
            match manager.ensure_downloaded().await {
                Ok(final_path) => {
                    let transcriber = WhisperTranscriber::new(&final_path, config.gpu.preference)
                        .expect("downloaded model should initialize after validation");
                    report_execution_path(transcriber.capability_report());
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

#[cfg(feature = "whisper-backend")]
fn report_execution_path(report: &BackendCapabilityReport) {
    let compiled_backend = report.compiled_gpu_backend.unwrap_or("none");

    match report.effective_execution {
        EffectiveExecution::Cpu => {
            println!(
                "transcription execution path: cpu (compiled_gpu_backend={}, reason={})",
                compiled_backend,
                report.fallback_reason.unwrap_or("none")
            );
        }
        EffectiveExecution::Gpu => {
            println!("transcription execution path: gpu (compiled_gpu_backend={compiled_backend})");
        }
    }
}
