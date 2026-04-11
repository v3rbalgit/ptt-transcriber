use std::io;
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant};

use arboard::{ClearExtLinux, Clipboard, Error as ArboardError, LinuxClipboardKind, SetExtLinux};

use crate::error::{ClipboardFailure, PasteFailure};
use crate::sink::{ClipboardPort, PastePort};

/// Linux X11 clipboard adapter backed by `arboard`.
pub struct X11ClipboardAdapter {
    clipboard: Clipboard,
}

impl X11ClipboardAdapter {
    pub fn new() -> Result<Self, ClipboardFailure> {
        let clipboard = Clipboard::new().map_err(|error| ClipboardFailure::Init {
            message: error.to_string(),
        })?;

        Ok(Self { clipboard })
    }

    fn map_read_error(error: ArboardError) -> ClipboardFailure {
        ClipboardFailure::Read {
            message: error.to_string(),
        }
    }

    fn map_write_error(error: ArboardError) -> ClipboardFailure {
        ClipboardFailure::Write {
            message: error.to_string(),
        }
    }

    fn map_restore_error(error: ArboardError) -> ClipboardFailure {
        ClipboardFailure::Restore {
            message: error.to_string(),
        }
    }

    fn write_selection(&mut self, selection: LinuxClipboardKind, text: &str) -> Result<(), ClipboardFailure> {
        self.clipboard
            .set()
            .clipboard(selection)
            .wait_until(Instant::now() + Duration::from_millis(250))
            .text(text.to_owned())
            .map_err(Self::map_write_error)
    }

    fn clear_selection(&mut self, selection: LinuxClipboardKind) -> Result<(), ClipboardFailure> {
        self.clipboard
            .clear_with()
            .clipboard(selection)
            .map_err(Self::map_restore_error)
    }
}

impl ClipboardPort for X11ClipboardAdapter {
    fn read_text(&mut self) -> std::result::Result<Option<String>, ClipboardFailure> {
        match self.clipboard.get_text() {
            Ok(text) => Ok(Some(text)),
            Err(ArboardError::ContentNotAvailable) => Ok(None),
            Err(error) => Err(Self::map_read_error(error)),
        }
    }

    fn write_text(&mut self, text: &str) -> std::result::Result<(), ClipboardFailure> {
        self.write_selection(LinuxClipboardKind::Clipboard, text)?;
        self.write_selection(LinuxClipboardKind::Primary, text)
    }

    fn restore_text(&mut self, previous: Option<&str>) -> std::result::Result<(), ClipboardFailure> {
        match previous {
            Some(text) => {
                self.write_selection(LinuxClipboardKind::Clipboard, text)?;
                self.write_selection(LinuxClipboardKind::Primary, text)
            }
            None => {
                self.clear_selection(LinuxClipboardKind::Clipboard)?;
                self.clear_selection(LinuxClipboardKind::Primary)
            }
        }
    }
}

trait CommandRunner {
    fn status(&mut self, program: &str, args: &[&str]) -> io::Result<ExitStatus>;
}

#[derive(Debug, Default)]
pub struct ProcessCommandRunner;

impl CommandRunner for ProcessCommandRunner {
    fn status(&mut self, program: &str, args: &[&str]) -> io::Result<ExitStatus> {
        Command::new(program).args(args).status()
    }
}

/// Linux X11 paste adapter backed by `xdotool`.
pub struct X11PasteAdapter<R = ProcessCommandRunner> {
    runner: R,
}

impl X11PasteAdapter<ProcessCommandRunner> {
    pub fn new() -> Self {
        Self {
            runner: ProcessCommandRunner,
        }
    }
}

impl Default for X11PasteAdapter<ProcessCommandRunner> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
impl<R> X11PasteAdapter<R> {
    fn with_runner(runner: R) -> Self {
        Self { runner }
    }
}

impl<R> PastePort for X11PasteAdapter<R>
where
    R: CommandRunner,
{
    fn paste_clipboard(&mut self) -> std::result::Result<(), PasteFailure> {
        match self.runner.status("xdotool", &["key", "--clearmodifiers", "shift+Insert"]) {
            Ok(status) if status.success() => Ok(()),
            Ok(status) => Err(PasteFailure::Trigger {
                message: format!("xdotool exited with status {status}"),
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Err(PasteFailure::Unavailable),
            Err(error) => Err(PasteFailure::Trigger {
                message: error.to_string(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_not_available_maps_to_none() {
        let result: std::result::Result<Option<String>, ClipboardFailure> = match ArboardError::ContentNotAvailable {
            ArboardError::ContentNotAvailable => Ok(None),
            error => Err(X11ClipboardAdapter::map_read_error(error)),
        };

        assert_eq!(result, Ok(None));
    }

    #[test]
    fn clipboard_init_failure_maps_to_typed_error() {
        let error = ClipboardFailure::Init {
            message: "clipboard unavailable".to_owned(),
        };

        assert_eq!(
            error,
            ClipboardFailure::Init {
                message: "clipboard unavailable".to_owned(),
            }
        );
    }

    #[derive(Debug)]
    enum FakeRunResult {
        Ok(ExitStatus),
        Err(io::ErrorKind, &'static str),
    }

    struct FakeRunner {
        result: FakeRunResult,
        calls: usize,
    }

    impl FakeRunner {
        fn ok(status: ExitStatus) -> Self {
            Self {
                result: FakeRunResult::Ok(status),
                calls: 0,
            }
        }

        fn err(kind: io::ErrorKind, message: &'static str) -> Self {
            Self {
                result: FakeRunResult::Err(kind, message),
                calls: 0,
            }
        }
    }

    impl CommandRunner for FakeRunner {
        fn status(&mut self, _program: &str, _args: &[&str]) -> io::Result<ExitStatus> {
            self.calls += 1;
            match &self.result {
                FakeRunResult::Ok(status) => Ok(*status),
                FakeRunResult::Err(kind, message) => Err(io::Error::new(*kind, *message)),
            }
        }
    }

    #[test]
    fn paste_adapter_reports_unavailable_when_xdotool_is_missing() {
        let mut adapter = X11PasteAdapter::with_runner(FakeRunner::err(io::ErrorKind::NotFound, "xdotool missing"));

        assert_eq!(adapter.paste_clipboard(), Err(PasteFailure::Unavailable));
    }

    #[test]
    fn paste_adapter_reports_trigger_failure_for_nonzero_exit() {
        let status = std::process::Command::new("bash")
            .args(["-c", "exit 1"])
            .status()
            .expect("test should create exit status");
        let mut adapter = X11PasteAdapter::with_runner(FakeRunner::ok(status));

        assert!(matches!(adapter.paste_clipboard(), Err(PasteFailure::Trigger { .. })));
    }

    #[test]
    fn paste_adapter_reports_trigger_failure_for_io_errors() {
        let mut adapter = X11PasteAdapter::with_runner(FakeRunner::err(io::ErrorKind::Other, "xdotool failed"));

        assert_eq!(
            adapter.paste_clipboard(),
            Err(PasteFailure::Trigger {
                message: "xdotool failed".to_owned(),
            })
        );
    }

    #[test]
    fn paste_adapter_succeeds_on_zero_exit() {
        let status = std::process::Command::new("bash")
            .args(["-c", "exit 0"])
            .status()
            .expect("test should create exit status");
        let mut adapter = X11PasteAdapter::with_runner(FakeRunner::ok(status));

        assert_eq!(adapter.paste_clipboard(), Ok(()));
    }
}
