mod hotkey;
mod orchestrator;
mod output;
mod runtime;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ptt_audio::CpalRecorder;
use ptt_config::{AppConfig, ConfigValidationError};
use ptt_core::PttEvent;
use ptt_output::{DeliveryMethod, OutputError};
use ptt_transcription::{
    BackendCapabilityReport, EffectiveExecution, ModelReadiness, TranscriptionError, WhisperModelManager,
    WhisperTranscriber,
};
use signal_hook::consts::signal::{SIGINT, SIGTERM};
use thiserror::Error;

#[derive(Debug, Error)]
enum AppError {
    #[error(transparent)]
    Config(#[from] ConfigValidationError),
    #[error(transparent)]
    Startup(#[from] StartupError),
    #[error(transparent)]
    Daemon(#[from] DaemonLoopError),
}

#[derive(Debug, Error)]
enum StartupError {
    #[error(transparent)]
    Hotkey(#[from] hotkey::HotkeyError),
    #[error(transparent)]
    Output(#[from] OutputError),
    #[error(transparent)]
    Transcription(#[from] TranscriptionError),
    #[error("failed to register shutdown signal handler")]
    SignalRegistration {
        #[source]
        source: std::io::Error,
    },
}

#[derive(Debug, Error)]
enum DaemonLoopError {
    #[error(transparent)]
    Hotkey(#[from] hotkey::HotkeyError),
    #[error(transparent)]
    Orchestrator(#[from] orchestrator::OrchestratorError),
    #[error("hotkey start produced unexpected orchestrator outcome: {0:?}")]
    UnexpectedStartOutcome(orchestrator::OrchestratorOutcome),
    #[error("hotkey press during recording produced unexpected orchestrator outcome: {0:?}")]
    UnexpectedPressWhileRecording(orchestrator::OrchestratorOutcome),
    #[error("hotkey release produced unexpected orchestrator outcome: {0:?}")]
    UnexpectedReleaseOutcome(orchestrator::OrchestratorOutcome),
}

fn main() {
    if let Err(error) = run() {
        eprintln!("ptt-transcriber failed: {error}");
    }
}

fn run() -> Result<(), AppError> {
    let config = AppConfig::default();
    config.validate()?;
    let startup_runtime = tokio::runtime::Runtime::new().expect("startup runtime should build");

    #[cfg(target_os = "linux")]
    {
        let runtime = startup_runtime.block_on(build_linux_runtime(&config))?;
        println!("runtime ready: mode={:?}", runtime.output().mode());

        let recorder = CpalRecorder::new();
        let mut orchestrator = orchestrator::AppOrchestrator::new(runtime, recorder);
        println!("recording adapter ready: source=default-input-device");

        let mut hotkey_adapter =
            hotkey::LinuxGlobalHotkeyAdapter::new(&config.hotkey.shortcut).map_err(StartupError::from)?;
        println!("hotkey adapter ready: shortcut={}", config.hotkey.shortcut);

        let shutdown = register_shutdown_flag()?;
        run_daemon_loop(&mut hotkey_adapter, shutdown.as_ref(), |event| {
            orchestrator.handle_event(event).map_err(DaemonLoopError::from)
        })?;
        println!("daemon loop exited cleanly");
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = startup_runtime.block_on(ensure_model_ready(&config.transcription))?;
        println!("non-linux build validated model readiness only");
    }

    Ok(())
}

async fn ensure_model_ready(config: &ptt_config::TranscriptionConfig) -> Result<WhisperTranscriber, StartupError> {
    let manager = WhisperModelManager::new(config);
    match manager.probe() {
        ModelReadiness::Ready { path } => {
            let transcriber = WhisperTranscriber::new(&path, config.gpu.preference)?;
            report_execution_path(transcriber.capability_report());
            println!("transcription model ready: {}", path.display());
            Ok(transcriber)
        }
        ModelReadiness::Missing { path, .. } | ModelReadiness::Corrupted { path, .. } => {
            println!("transcription model not ready at {}; downloading...", path.display());
            let final_path = manager.ensure_downloaded().await?;
            let transcriber = WhisperTranscriber::new(&final_path, config.gpu.preference)?;
            report_execution_path(transcriber.capability_report());
            println!("transcription model downloaded: {}", final_path.display());
            Ok(transcriber)
        }
    }
}

#[cfg(target_os = "linux")]
async fn build_linux_runtime(config: &AppConfig) -> Result<runtime::LinuxAppRuntime, StartupError> {
    let transcriber = ensure_model_ready(&config.transcription).await?;
    let output = output::build_linux_output(&config.output)?;
    Ok(runtime::AppRuntime::new(transcriber, output))
}

fn register_shutdown_flag() -> Result<Arc<AtomicBool>, StartupError> {
    let shutdown = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(SIGINT, Arc::clone(&shutdown))
        .map_err(|source| StartupError::SignalRegistration { source })?;
    signal_hook::flag::register(SIGTERM, Arc::clone(&shutdown))
        .map_err(|source| StartupError::SignalRegistration { source })?;
    Ok(shutdown)
}

#[derive(Debug, PartialEq, Eq)]
enum CycleControl {
    Completed(DeliveryMethod),
    Shutdown,
}

enum PollResult {
    Event(PttEvent),
    Timeout,
    Shutdown,
}

fn run_daemon_loop<A, H>(adapter: &mut A, shutdown: &AtomicBool, mut handle_event: H) -> Result<(), DaemonLoopError>
where
    A: hotkey::HotkeyAdapter,
    H: FnMut(PttEvent) -> Result<orchestrator::OrchestratorOutcome, DaemonLoopError>,
{
    const HOTKEY_POLL_INTERVAL: Duration = Duration::from_millis(250);
    const ERROR_BACKOFF: Duration = Duration::from_millis(250);

    loop {
        if shutdown.load(Ordering::Relaxed) {
            return Ok(());
        }

        match run_single_hotkey_cycle_with_shutdown(adapter, shutdown, HOTKEY_POLL_INTERVAL, &mut handle_event) {
            Ok(CycleControl::Completed(outcome)) => {
                println!("hotkey cycle delivery outcome: {:?}", outcome);
            }
            Ok(CycleControl::Shutdown) => return Ok(()),
            Err(error) => {
                eprintln!("hotkey cycle failed (continuing daemon loop): {error}");
                std::thread::sleep(ERROR_BACKOFF);
            }
        }
    }
}

fn run_single_hotkey_cycle_with_shutdown<A, H>(
    adapter: &mut A,
    shutdown: &AtomicBool,
    poll_interval: Duration,
    mut handle_event: H,
) -> Result<CycleControl, DaemonLoopError>
where
    A: hotkey::HotkeyAdapter,
    H: FnMut(PttEvent) -> Result<orchestrator::OrchestratorOutcome, DaemonLoopError>,
{
    loop {
        match poll_hotkey_or_shutdown(adapter, shutdown, poll_interval)? {
            PollResult::Event(PttEvent::HotkeyPressed) => match handle_event(PttEvent::HotkeyPressed)? {
                orchestrator::OrchestratorOutcome::RecordingStarted => break,
                orchestrator::OrchestratorOutcome::Noop => continue,
                other => return Err(DaemonLoopError::UnexpectedStartOutcome(other)),
            },
            PollResult::Event(PttEvent::HotkeyReleased) | PollResult::Timeout => continue,
            PollResult::Shutdown => return Ok(CycleControl::Shutdown),
        }
    }

    loop {
        match poll_hotkey_or_shutdown(adapter, shutdown, poll_interval)? {
            PollResult::Event(PttEvent::HotkeyPressed) => match handle_event(PttEvent::HotkeyPressed)? {
                orchestrator::OrchestratorOutcome::Noop => continue,
                other => return Err(DaemonLoopError::UnexpectedPressWhileRecording(other)),
            },
            PollResult::Event(PttEvent::HotkeyReleased) => match handle_event(PttEvent::HotkeyReleased)? {
                orchestrator::OrchestratorOutcome::TranscriptDelivered(outcome) => {
                    return Ok(CycleControl::Completed(outcome));
                }
                other => return Err(DaemonLoopError::UnexpectedReleaseOutcome(other)),
            },
            PollResult::Timeout => continue,
            PollResult::Shutdown => return Ok(CycleControl::Shutdown),
        }
    }
}

fn poll_hotkey_or_shutdown<A>(
    adapter: &mut A,
    shutdown: &AtomicBool,
    poll_interval: Duration,
) -> Result<PollResult, DaemonLoopError>
where
    A: hotkey::HotkeyAdapter,
{
    if shutdown.load(Ordering::Relaxed) {
        return Ok(PollResult::Shutdown);
    }

    match adapter.next_event_timeout(poll_interval)? {
        Some(event) => Ok(PollResult::Event(event)),
        None => Ok(PollResult::Timeout),
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct FakeHotkeyAdapter {
        events: Vec<PttEvent>,
        cursor: usize,
    }

    impl FakeHotkeyAdapter {
        fn new(events: Vec<PttEvent>) -> Self {
            Self { events, cursor: 0 }
        }
    }

    impl hotkey::HotkeyAdapter for FakeHotkeyAdapter {
        fn next_event_timeout(&mut self, _timeout: Duration) -> Result<Option<PttEvent>, hotkey::HotkeyError> {
            if self.cursor >= self.events.len() {
                return Ok(None);
            }

            let event = self.events.get(self.cursor).copied().ok_or(hotkey::HotkeyError::ListenFailed {
                message: "no more hotkey events".to_owned(),
            })?;
            self.cursor += 1;
            Ok(Some(event))
        }
    }

    #[test]
    fn single_hotkey_cycle_ignores_duplicate_press_before_release() {
        let mut adapter = FakeHotkeyAdapter::new(vec![
            PttEvent::HotkeyReleased,
            PttEvent::HotkeyPressed,
            PttEvent::HotkeyPressed,
            PttEvent::HotkeyReleased,
        ]);
        let mut handled = Vec::new();

        let shutdown = AtomicBool::new(false);
        let outcome =
            run_single_hotkey_cycle_with_shutdown(&mut adapter, &shutdown, Duration::from_millis(1), |event| {
                handled.push(event);
                match handled.as_slice() {
                    [PttEvent::HotkeyPressed] => Ok(orchestrator::OrchestratorOutcome::RecordingStarted),
                    [PttEvent::HotkeyPressed, PttEvent::HotkeyPressed] => Ok(orchestrator::OrchestratorOutcome::Noop),
                    [
                        PttEvent::HotkeyPressed,
                        PttEvent::HotkeyPressed,
                        PttEvent::HotkeyReleased,
                    ] => Ok(orchestrator::OrchestratorOutcome::TranscriptDelivered(
                        ptt_output::DeliveryMethod::TextInjection,
                    )),
                    _ => Err(DaemonLoopError::Hotkey(hotkey::HotkeyError::ListenFailed {
                        message: "unexpected event sequence".to_owned(),
                    })),
                }
            })
            .map(|control| match control {
                CycleControl::Completed(outcome) => outcome,
                CycleControl::Shutdown => panic!("single cycle test should not shutdown"),
            })
            .expect("single hotkey cycle should complete");

        assert_eq!(
            handled,
            vec![
                PttEvent::HotkeyPressed,
                PttEvent::HotkeyPressed,
                PttEvent::HotkeyReleased
            ]
        );
        assert_eq!(outcome, ptt_output::DeliveryMethod::TextInjection);
    }

    #[test]
    fn hotkey_cycle_propagates_adapter_failures() {
        struct FailingHotkeyAdapter;

        impl hotkey::HotkeyAdapter for FailingHotkeyAdapter {
            fn next_event_timeout(&mut self, _timeout: Duration) -> Result<Option<PttEvent>, hotkey::HotkeyError> {
                Err(hotkey::HotkeyError::ListenFailed {
                    message: "hotkey receiver failed".to_owned(),
                })
            }
        }

        let mut adapter = FailingHotkeyAdapter;

        let shutdown = AtomicBool::new(false);
        let error =
            run_single_hotkey_cycle_with_shutdown(&mut adapter, &shutdown, Duration::from_millis(1), |_event| {
                Ok(orchestrator::OrchestratorOutcome::Noop)
            })
            .expect_err("missing events should fail");

        assert!(matches!(
            error,
            DaemonLoopError::Hotkey(hotkey::HotkeyError::ListenFailed { .. })
        ));
    }

    #[test]
    fn daemon_loop_processes_multiple_cycles() {
        let mut adapter = FakeHotkeyAdapter::new(vec![
            PttEvent::HotkeyPressed,
            PttEvent::HotkeyReleased,
            PttEvent::HotkeyPressed,
            PttEvent::HotkeyReleased,
        ]);
        let shutdown = AtomicBool::new(false);
        let mut delivered = Vec::new();
        let mut handled = 0usize;

        let result = run_daemon_loop(&mut adapter, &shutdown, |_event| {
            handled += 1;
            match handled {
                1 | 3 => Ok(orchestrator::OrchestratorOutcome::RecordingStarted),
                2 | 4 => {
                    delivered.push(handled);
                    if handled == 4 {
                        shutdown.store(true, Ordering::Relaxed);
                    }
                    Ok(orchestrator::OrchestratorOutcome::TranscriptDelivered(
                        ptt_output::DeliveryMethod::TextInjection,
                    ))
                }
                _ => Err(DaemonLoopError::Hotkey(hotkey::HotkeyError::ListenFailed {
                    message: "unexpected daemon event sequence".to_owned(),
                })),
            }
        });

        assert!(matches!(result, Ok(())));
        assert_eq!(delivered, vec![2, 4]);
    }

    #[test]
    fn daemon_loop_recovers_after_cycle_error() {
        let mut adapter = FakeHotkeyAdapter::new(vec![
            PttEvent::HotkeyPressed,
            PttEvent::HotkeyReleased,
            PttEvent::HotkeyPressed,
            PttEvent::HotkeyReleased,
        ]);
        let shutdown = AtomicBool::new(false);
        let mut handled = 0usize;
        let mut successes = 0usize;

        let result = run_daemon_loop(&mut adapter, &shutdown, |_event| {
            handled += 1;
            match handled {
                1 => Ok(orchestrator::OrchestratorOutcome::RecordingStarted),
                2 => Err(DaemonLoopError::Hotkey(hotkey::HotkeyError::ListenFailed {
                    message: "transcription failed".to_owned(),
                })),
                3 => Ok(orchestrator::OrchestratorOutcome::RecordingStarted),
                4 => {
                    successes += 1;
                    shutdown.store(true, Ordering::Relaxed);
                    Ok(orchestrator::OrchestratorOutcome::TranscriptDelivered(
                        ptt_output::DeliveryMethod::TextInjection,
                    ))
                }
                _ => Err(DaemonLoopError::Hotkey(hotkey::HotkeyError::ListenFailed {
                    message: "unexpected daemon event sequence".to_owned(),
                })),
            }
        });

        assert!(matches!(result, Ok(())));
        assert_eq!(successes, 1);
    }

    #[test]
    fn daemon_loop_exits_when_shutdown_signal_arrives_before_cycle() {
        let mut adapter = FakeHotkeyAdapter::new(vec![PttEvent::HotkeyPressed]);
        let shutdown = AtomicBool::new(true);

        let result = run_daemon_loop(&mut adapter, &shutdown, |_event| Ok(orchestrator::OrchestratorOutcome::Noop));

        assert!(matches!(result, Ok(())));
        assert_eq!(adapter.cursor, 0);
    }

    #[test]
    fn cycle_shutdown_returns_without_waiting_for_release_delivery() {
        let mut adapter = FakeHotkeyAdapter::new(vec![PttEvent::HotkeyPressed]);
        let shutdown = AtomicBool::new(false);
        let mut handled = Vec::new();

        let result =
            run_single_hotkey_cycle_with_shutdown(&mut adapter, &shutdown, Duration::from_millis(1), |event| {
                handled.push(event);
                shutdown.store(true, Ordering::Relaxed);
                Ok(orchestrator::OrchestratorOutcome::RecordingStarted)
            });

        assert!(matches!(result, Ok(CycleControl::Shutdown)));
        assert_eq!(handled, vec![PttEvent::HotkeyPressed]);
    }
}
