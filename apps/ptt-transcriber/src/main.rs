//! PTT-Transcriber: push-to-talk speech-to-text desktop app.
//!
//! Runs as a system tray application. A background daemon thread polls for
//! hotkey press/release events and drives the record -> transcribe -> deliver
//! pipeline. The Tauri shell provides the tray icon, settings window, and
//! single-instance enforcement.
//!
//! Architecture:
//! - `main()` loads config, initializes logging, builds the Tauri shell
//! - `setup_tauri_shell()` creates the tray menu, the live-config control
//!   channel (`crossbeam_channel::Sender<DaemonControl>` goes into Tauri
//!   managed state), and spawns the daemon thread with the receiver
//! - `run_daemon()` constructs the runtime and enters the hotkey poll loop
//! - `run_daemon_loop()` / `run_single_hotkey_cycle_with_shutdown()` drive
//!   the press -> record -> release -> transcribe -> deliver state machine;
//!   the daemon's `handle_event` closure drains pending control messages
//!   before each event so live-applied settings (output mode, language)
//!   take effect on the next transcription

mod control;
mod hotkey;
mod logging;
mod orchestrator;
mod output;
mod runtime;
mod settings;
mod shell_actions;
#[cfg(test)]
mod test_support;
mod tray;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crossbeam_channel::Receiver;
use ptt_audio::{CpalRecorder, CpalRecorderError};
use ptt_config::{AppConfig, LoggingConfig, LoggingMode, default_config_path, load_or_default};
use ptt_core::PttEvent;
use ptt_output::{DeliveryMethod, OutputError};
use ptt_transcription::{
    BackendCapabilityReport, EffectiveExecution, ModelReadiness, ModelSelectionReport, TranscriptionError,
    WhisperModelManager, WhisperTranscriber, resolve_transcription_config,
};
use ptt_translation::{M2m100Translator, TranslationError, TranslationModelManager, TranslationModelReadiness};

use crate::control::DaemonControl;
use tauri::{
    Manager,
    menu::{Menu, MenuItem},
    tray::{TrayIcon, TrayIconBuilder},
};
use thiserror::Error;
use tray::ShellStatus;

const TRAY_ID: &str = "main-tray";
const HELP_WINDOW_LABEL: &str = "main";
const SETTINGS_WINDOW_LABEL: &str = "settings";

#[derive(Debug, Error)]
enum AppError {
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
    Recorder(#[from] CpalRecorderError),
    #[error(transparent)]
    Output(#[from] OutputError),
    #[error(transparent)]
    Transcription(#[from] TranscriptionError),
    #[error(transparent)]
    Translation(#[from] TranslationError),
    #[error("failed to create startup runtime: {0}")]
    RuntimeInit(std::io::Error),
    #[error(transparent)]
    Tauri(#[from] tauri::Error),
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
    let config_path = default_config_path();
    let config_source = if config_path.exists() {
        ConfigSource::File(config_path.clone())
    } else {
        ConfigSource::Defaults(config_path.clone())
    };

    let config = match load_or_default() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("ptt-transcriber failed to load config at {}: {error}", config_path.display());
            return;
        }
    };

    let logging_mode = config.logging.mode;
    let logging_guard = match logging::init_logging(&config.logging) {
        Ok(guard) => guard,
        Err(error) => {
            eprintln!("ptt-transcriber failed to initialize logging: {error}");
            return;
        }
    };

    log_logging_configuration(&config.logging);
    log_config_source(&config_source);

    // The shutdown flag is set by the Tauri RunEvent::ExitRequested handler so
    // the background daemon thread can drain cleanly before the process exits.
    let shutdown = Arc::new(AtomicBool::new(false));

    let run_result = build_tauri_app(config, logging_guard, &shutdown);
    if let Err(error) = run_result {
        match logging_mode {
            LoggingMode::Off => eprintln!("ptt-transcriber failed: {error}"),
            _ => tracing::error!(%error, "ptt-transcriber failed"),
        }
    }
}

fn build_tauri_app(
    config: AppConfig,
    logging_guard: logging::LoggingGuard,
    shutdown: &Arc<AtomicBool>,
) -> Result<(), AppError> {
    let shutdown_for_setup = Arc::clone(shutdown);
    let shutdown_for_events = Arc::clone(shutdown);

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_app, args, cwd| {
            tracing::warn!(?args, ?cwd, "blocked second app instance");
        }))
        .invoke_handler(tauri::generate_handler![
            settings::load_settings,
            settings::save_settings,
            settings::restart_app,
            settings::hide_window
        ])
        .setup(move |app| setup_tauri_shell(app, config, logging_guard, &shutdown_for_setup).map_err(Into::into))
        .on_window_event(|window, event| {
            // The shell keeps a hidden help/about window alive and only quits
            // through the explicit tray action.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .map_err(StartupError::from)?;

    app.run(move |_app_handle, event| {
        if matches!(event, tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit) {
            shutdown_for_events.store(true, Ordering::Relaxed);
        }
    });

    Ok(())
}

/// Stored in Tauri managed state to prevent the tray icon from being dropped.
struct ManagedTray {
    _icon: TrayIcon,
}

/// Stored in Tauri managed state so `update_shell_status` can update
/// the status menu item text from any context with an `AppHandle`.
struct ManagedStatusItem {
    item: MenuItem<tauri::Wry>,
}

fn setup_tauri_shell(
    app: &mut tauri::App,
    config: AppConfig,
    logging_guard: logging::LoggingGuard,
    shutdown: &Arc<AtomicBool>,
) -> Result<(), StartupError> {
    app.manage(logging_guard);

    let status_item = MenuItem::with_id(app, "status", ShellStatus::Initializing.status_label(), false, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let help_item = MenuItem::with_id(app, "help", "Help / About", true, None::<&str>)?;
    let open_config_item = MenuItem::with_id(app, "open_config", "Open Config Folder", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&status_item, &settings_item, &help_item, &open_config_item, &quit_item])?;
    app.manage(ManagedStatusItem {
        item: status_item.clone(),
    });

    let shutdown_for_menu = Arc::clone(shutdown);
    let tray_icon = ShellStatus::Initializing.icon().map_err(StartupError::from)?;
    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .show_menu_on_left_click(true)
        .tooltip(ShellStatus::Initializing.tooltip())
        .icon(tray_icon)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "settings" => show_window(app, SETTINGS_WINDOW_LABEL),
            "help" => show_window(app, HELP_WINDOW_LABEL),
            "open_config" => {
                if let Err(error) = shell_actions::open_config_directory() {
                    tracing::warn!(%error, "failed to open config directory");
                }
            }
            "quit" => {
                shutdown_for_menu.store(true, Ordering::Relaxed);
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;
    app.manage(ManagedTray { _icon: tray });
    update_shell_status(app.handle(), ShellStatus::Initializing);

    // Live-apply control channel: settings command (off-main-thread) sends
    // `DaemonControl` messages, daemon thread drains them on each hotkey
    // event before delegating to the orchestrator.
    let (control_tx, control_rx) = crossbeam_channel::unbounded::<DaemonControl>();
    app.manage(control_tx);

    // Construct the daemon runtime after the shell is alive. The thread handle
    // is intentionally dropped -- Tauri's `app.run()` blocks until the process
    // exits, and the `shutdown` flag signals the daemon to drain before the OS
    // reclaims the thread.
    let shutdown_for_thread = Arc::clone(shutdown);
    let app_handle = app.handle().clone();
    let _daemon_thread = spawn_daemon_thread(config, control_rx, shutdown_for_thread, app_handle);

    tracing::info!("tauri tray shell ready");
    Ok(())
}

fn spawn_daemon_thread(
    config: AppConfig,
    control_rx: Receiver<DaemonControl>,
    shutdown: Arc<AtomicBool>,
    app_handle: tauri::AppHandle,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        if let Err(error) = run_daemon(&config, &control_rx, &shutdown, &app_handle) {
            report_daemon_failure(&app_handle, error);
        }
    })
}

fn run_daemon(
    config: &AppConfig,
    control_rx: &Receiver<DaemonControl>,
    shutdown: &Arc<AtomicBool>,
    app_handle: &tauri::AppHandle,
) -> Result<(), AppError> {
    let startup_runtime = build_startup_runtime()?;
    let runtime = startup_runtime.block_on(build_platform_runtime(config))?;
    tracing::info!(mode = ?runtime.output().mode(), "runtime ready");

    let mut recorder = CpalRecorder::new();
    recorder.warmup_capture().map_err(StartupError::from)?;
    let mut orchestrator = orchestrator::AppOrchestrator::new(runtime, recorder);
    tracing::info!(source = "default-input-device", preroll_ms = 400, "recording adapter ready");

    let mut hotkey_adapter = hotkey::GlobalHotkeyAdapter::new(&config.hotkey.shortcut).map_err(StartupError::from)?;
    tracing::info!(shortcut = %config.hotkey.shortcut, "hotkey adapter ready");
    update_shell_status(app_handle, ShellStatus::Ready);

    run_daemon_loop(
        &mut hotkey_adapter,
        shutdown.as_ref(),
        |status| update_shell_status(app_handle, status),
        |event| {
            // Drain live-config updates before processing the event so the
            // about-to-fire transcribe/deliver call sees the new mode/language.
            // Single closure captures &mut orchestrator -- avoids the two-closure
            // borrow conflict that a separate apply_control closure would cause.
            while let Ok(message) = control_rx.try_recv() {
                tracing::debug!(?message, "applying live config update");
                orchestrator.apply_control(message);
            }
            orchestrator.handle_event(event).map_err(DaemonLoopError::from)
        },
    )?;
    tracing::info!("daemon loop exited cleanly");
    Ok(())
}

async fn build_platform_runtime(config: &AppConfig) -> Result<runtime::PlatformRuntime, StartupError> {
    let transcriber = ensure_model_ready(&config.transcription).await?;
    let output = output::build_platform_output(&config.output);
    if config.transcription.translation.enabled {
        let translator = ensure_translation_model_ready(&config.transcription.translation).await?;
        Ok(runtime::AppRuntime::with_translation(
            transcriber,
            Box::new(translator),
            config.transcription.translation.target_language.clone(),
            output,
        ))
    } else {
        Ok(runtime::AppRuntime::new(transcriber, output))
    }
}

async fn ensure_translation_model_ready(
    config: &ptt_config::TranslationConfig,
) -> Result<M2m100Translator, StartupError> {
    let manager = TranslationModelManager::new(config);
    let model_directory = match manager.probe() {
        TranslationModelReadiness::Ready { path } => path,
        TranslationModelReadiness::Missing { path } | TranslationModelReadiness::Corrupted { path, .. } => {
            tracing::info!(
                path = %path.display(),
                repository = TranslationModelManager::model_repository(),
                revision = TranslationModelManager::model_revision(),
                "translation model not ready; downloading verified artifacts"
            );
            manager.ensure_downloaded().await?
        }
    };

    let translator = M2m100Translator::new(&model_directory)?;
    tracing::info!(
        path = %model_directory.display(),
        target_language = %config.target_language,
        backend = "ctranslate2-m2m100-418m-int8",
        execution = "cpu",
        "translation model ready"
    );
    Ok(translator)
}

async fn ensure_model_ready(config: &ptt_config::TranscriptionConfig) -> Result<WhisperTranscriber, StartupError> {
    let (resolved_config, selection_report) = resolve_transcription_config(config);
    report_model_selection(&selection_report);
    let manager = WhisperModelManager::new(&resolved_config);
    match manager.probe() {
        ModelReadiness::Ready { path } => {
            let transcriber = WhisperTranscriber::new(&path, &resolved_config)?;
            report_execution_path(transcriber.capability_report());
            tracing::info!(path = %path.display(), "transcription model ready");
            Ok(transcriber)
        }
        ModelReadiness::Missing { path, .. } | ModelReadiness::Corrupted { path, .. } => {
            tracing::info!(path = %path.display(), "transcription model not ready; downloading");
            let final_path = manager.ensure_downloaded().await?;
            let transcriber = WhisperTranscriber::new(&final_path, &resolved_config)?;
            report_execution_path(transcriber.capability_report());
            tracing::info!(path = %final_path.display(), "transcription model downloaded");
            Ok(transcriber)
        }
    }
}

fn report_model_selection(report: &ModelSelectionReport) {
    if report.auto_selected {
        if let Some(preset) = report.selected_preset {
            tracing::info!(
                configured_model = %report.configured_model,
                selected_model = %report.selected_model,
                preset = preset.label(),
                detected_ram_gb = report.detected_ram_gb,
                gpu_available = report.gpu_available,
                "transcription model auto-selected"
            );
        }
    } else {
        tracing::info!(selected_model = %report.selected_model, "using configured transcription model");
    }
}

fn build_startup_runtime() -> Result<tokio::runtime::Runtime, AppError> {
    tokio::runtime::Runtime::new()
        .map_err(StartupError::RuntimeInit)
        .map_err(AppError::from)
}

fn report_daemon_failure(app_handle: &tauri::AppHandle, error: impl std::fmt::Display) {
    let message = error.to_string();
    tracing::error!(error = %message, "daemon bootstrap failed");
    update_shell_status(app_handle, ShellStatus::Error);
}

fn show_window(app: &tauri::AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.show();
        let _ = window.unminimize();
        // X11 (and many other platforms) refuse programmatic focus stealing
        // unless the requesting window is currently topmost. Toggle the
        // always-on-top flag for one frame to satisfy that check, then drop
        // it so the window doesn't actually stay above everything.
        let _ = window.set_always_on_top(true);
        let _ = window.set_focus();
        let _ = window.set_always_on_top(false);
    }
}

fn update_shell_status(app_handle: &tauri::AppHandle, status: ShellStatus) {
    if let Some(state) = app_handle.try_state::<ManagedStatusItem>() {
        let _ = state.item.set_text(status.status_label());
    }

    if let Some(tray) = app_handle.tray_by_id(TRAY_ID) {
        if let Ok(icon) = status.icon() {
            let _ = tray.set_icon(Some(icon));
        }
        let _ = tray.set_tooltip(Some(status.tooltip()));
    }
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

fn run_daemon_loop<A, S, H>(
    adapter: &mut A,
    shutdown: &AtomicBool,
    mut set_status: S,
    mut handle_event: H,
) -> Result<(), DaemonLoopError>
where
    A: hotkey::HotkeyAdapter,
    S: FnMut(ShellStatus),
    H: FnMut(PttEvent) -> Result<orchestrator::OrchestratorOutcome, DaemonLoopError>,
{
    const HOTKEY_POLL_INTERVAL: Duration = Duration::from_millis(250);
    const ERROR_BACKOFF: Duration = Duration::from_millis(250);

    loop {
        if shutdown.load(Ordering::Relaxed) {
            return Ok(());
        }

        match run_single_hotkey_cycle_with_shutdown(
            adapter,
            shutdown,
            HOTKEY_POLL_INTERVAL,
            &mut set_status,
            &mut handle_event,
        ) {
            Ok(CycleControl::Completed(outcome)) => {
                set_status(ShellStatus::Ready);
                tracing::info!(outcome = ?outcome, "hotkey cycle delivered");
            }
            Ok(CycleControl::Shutdown) => return Ok(()),
            Err(error) => {
                set_status(ShellStatus::Error);
                tracing::warn!(%error, "hotkey cycle failed, continuing daemon loop");
                std::thread::sleep(ERROR_BACKOFF);
            }
        }
    }
}

fn run_single_hotkey_cycle_with_shutdown<A, S, H>(
    adapter: &mut A,
    shutdown: &AtomicBool,
    poll_interval: Duration,
    set_status: &mut S,
    mut handle_event: H,
) -> Result<CycleControl, DaemonLoopError>
where
    A: hotkey::HotkeyAdapter,
    S: FnMut(ShellStatus),
    H: FnMut(PttEvent) -> Result<orchestrator::OrchestratorOutcome, DaemonLoopError>,
{
    loop {
        match poll_hotkey_or_shutdown(adapter, shutdown, poll_interval)? {
            PollResult::Event(PttEvent::HotkeyPressed) => match handle_event(PttEvent::HotkeyPressed)? {
                orchestrator::OrchestratorOutcome::RecordingStarted => {
                    set_status(ShellStatus::Recording);
                    break;
                }
                orchestrator::OrchestratorOutcome::Noop => {}
                other => return Err(DaemonLoopError::UnexpectedStartOutcome(other)),
            },
            PollResult::Event(PttEvent::HotkeyReleased) | PollResult::Timeout => {}
            PollResult::Shutdown => return Ok(CycleControl::Shutdown),
        }
    }

    loop {
        match poll_hotkey_or_shutdown(adapter, shutdown, poll_interval)? {
            PollResult::Event(PttEvent::HotkeyPressed) => match handle_event(PttEvent::HotkeyPressed)? {
                orchestrator::OrchestratorOutcome::Noop => {}
                other => return Err(DaemonLoopError::UnexpectedPressWhileRecording(other)),
            },
            PollResult::Event(PttEvent::HotkeyReleased) => {
                set_status(ShellStatus::Processing);
                match handle_event(PttEvent::HotkeyReleased)? {
                    orchestrator::OrchestratorOutcome::TranscriptDelivered(outcome) => {
                        return Ok(CycleControl::Completed(outcome));
                    }
                    other => return Err(DaemonLoopError::UnexpectedReleaseOutcome(other)),
                }
            }
            PollResult::Timeout => {}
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
            tracing::info!(
                compiled_gpu_backend = compiled_backend,
                reason = report.fallback_reason.unwrap_or("none"),
                "transcription execution path: cpu",
            );
        }
        EffectiveExecution::Gpu => {
            tracing::info!(compiled_gpu_backend = compiled_backend, "transcription execution path: gpu",);
        }
    }
}

enum ConfigSource {
    File(std::path::PathBuf),
    Defaults(std::path::PathBuf),
}

fn log_config_source(source: &ConfigSource) {
    match source {
        ConfigSource::File(path) => tracing::info!(path = %path.display(), "loading config from file"),
        ConfigSource::Defaults(path) => {
            tracing::info!(path = %path.display(), "config file not found, using defaults");
        }
    }
}

fn log_logging_configuration(config: &LoggingConfig) {
    match config.mode {
        LoggingMode::Console => {
            tracing::info!(mode = "console", level = %config.level, "logging initialized");
        }
        LoggingMode::Dual => {
            if let Some(path) = config.resolved_log_path() {
                tracing::info!(mode = "dual", level = %config.level, path = %path.display(), "logging initialized");
            }
        }
        LoggingMode::Off => {}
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
        let mut set_status = |_| {};
        let outcome = run_single_hotkey_cycle_with_shutdown(
            &mut adapter,
            &shutdown,
            Duration::from_millis(1),
            &mut set_status,
            |event| {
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
            },
        )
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
        let mut set_status = |_| {};
        let error = run_single_hotkey_cycle_with_shutdown(
            &mut adapter,
            &shutdown,
            Duration::from_millis(1),
            &mut set_status,
            |_event| Ok(orchestrator::OrchestratorOutcome::Noop),
        )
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

        let result = run_daemon_loop(
            &mut adapter,
            &shutdown,
            |_| {},
            |_event| {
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
            },
        );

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

        let result = run_daemon_loop(
            &mut adapter,
            &shutdown,
            |_| {},
            |_event| {
                handled += 1;
                match handled {
                    1 | 3 => Ok(orchestrator::OrchestratorOutcome::RecordingStarted),
                    2 => Err(DaemonLoopError::Hotkey(hotkey::HotkeyError::ListenFailed {
                        message: "transcription failed".to_owned(),
                    })),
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
            },
        );

        assert!(matches!(result, Ok(())));
        assert_eq!(successes, 1);
    }

    #[test]
    fn daemon_loop_exits_when_shutdown_signal_arrives_before_cycle() {
        let mut adapter = FakeHotkeyAdapter::new(vec![PttEvent::HotkeyPressed]);
        let shutdown = AtomicBool::new(true);

        let result = run_daemon_loop(
            &mut adapter,
            &shutdown,
            |_| {},
            |_event| Ok(orchestrator::OrchestratorOutcome::Noop),
        );

        assert!(matches!(result, Ok(())));
        assert_eq!(adapter.cursor, 0);
    }

    #[test]
    fn cycle_shutdown_returns_without_waiting_for_release_delivery() {
        let mut adapter = FakeHotkeyAdapter::new(vec![PttEvent::HotkeyPressed]);
        let shutdown = AtomicBool::new(false);
        let mut handled = Vec::new();

        let mut set_status = |_| {};
        let result = run_single_hotkey_cycle_with_shutdown(
            &mut adapter,
            &shutdown,
            Duration::from_millis(1),
            &mut set_status,
            |event| {
                handled.push(event);
                shutdown.store(true, Ordering::Relaxed);
                Ok(orchestrator::OrchestratorOutcome::RecordingStarted)
            },
        );

        assert!(matches!(result, Ok(CycleControl::Shutdown)));
        assert_eq!(handled, vec![PttEvent::HotkeyPressed]);
    }
}
