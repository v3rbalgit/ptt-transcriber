use ptt_transcription::Transcript;

use crate::delivery::{ClipboardRestoreStatus, DeliveryMethod, DeliveryMode, DeliveryOutcome, DeliveryRequest};
use crate::error::{ClipboardFailure, OutputError, PasteFailure, Result};

/// Output delivery boundary used by later app/platform adapters.
pub trait OutputSink: Send {
    fn deliver(&mut self, transcript: &Transcript, request: DeliveryRequest) -> Result<DeliveryOutcome>;
}

/// Clipboard operations required by the pure output boundary.
pub trait ClipboardPort {
    fn read_text(&mut self) -> std::result::Result<Option<String>, ClipboardFailure>;
    fn write_text(&mut self, text: &str) -> std::result::Result<(), ClipboardFailure>;
    fn restore_text(&mut self, previous: Option<&str>) -> std::result::Result<(), ClipboardFailure>;
}

/// Paste-trigger operations required by the pure output boundary.
pub trait PastePort {
    fn paste_clipboard(&mut self) -> std::result::Result<(), PasteFailure>;
}

/// Clipboard-backed sink with explicit paste fallback behavior.
#[derive(Debug)]
pub struct ClipboardPastingSink<C, P> {
    clipboard: C,
    paste: P,
}

impl<C, P> ClipboardPastingSink<C, P> {
    pub fn new(clipboard: C, paste: P) -> Self {
        Self { clipboard, paste }
    }
}

impl<C, P> OutputSink for ClipboardPastingSink<C, P>
where
    C: ClipboardPort + Send,
    P: PastePort + Send,
{
    fn deliver(&mut self, transcript: &Transcript, request: DeliveryRequest) -> Result<DeliveryOutcome> {
        match request.mode {
            DeliveryMode::ClipboardOnly => {
                self.clipboard.write_text(transcript.text())?;

                Ok(DeliveryOutcome {
                    method: DeliveryMethod::ClipboardOnly,
                    restore_status: ClipboardRestoreStatus::NotRequested,
                })
            }
            DeliveryMode::Paste => {
                let previous = if request.restore_clipboard {
                    self.clipboard.read_text()?
                } else {
                    None
                };

                self.clipboard.write_text(transcript.text())?;

                match self.paste.paste_clipboard() {
                    Ok(()) => {
                        let restore_status = if request.restore_clipboard {
                            match self.clipboard.restore_text(previous.as_deref()) {
                                Ok(()) => ClipboardRestoreStatus::Restored,
                                Err(error) => ClipboardRestoreStatus::Failed {
                                    message: error.to_string(),
                                },
                            }
                        } else {
                            ClipboardRestoreStatus::NotRequested
                        };

                        Ok(DeliveryOutcome {
                            method: DeliveryMethod::ClipboardPaste,
                            restore_status,
                        })
                    }
                    Err(PasteFailure::Unavailable) => Ok(DeliveryOutcome {
                        method: DeliveryMethod::ClipboardFallback,
                        restore_status: ClipboardRestoreStatus::NotRequested,
                    }),
                    Err(error) => Err(OutputError::Paste(error)),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum FakeClipboardBehavior {
        Healthy,
        ReadFails,
        WriteFails,
        RestoreFails,
    }

    #[derive(Debug, Clone)]
    struct FakeClipboard {
        current: Option<String>,
        behavior: FakeClipboardBehavior,
        writes: Vec<String>,
        restores: Vec<Option<String>>,
    }

    impl FakeClipboard {
        fn healthy() -> Self {
            Self {
                current: Some("existing clipboard".to_owned()),
                behavior: FakeClipboardBehavior::Healthy,
                writes: Vec::new(),
                restores: Vec::new(),
            }
        }

        fn with_behavior(behavior: FakeClipboardBehavior) -> Self {
            Self {
                behavior,
                ..Self::healthy()
            }
        }
    }

    impl ClipboardPort for FakeClipboard {
        fn read_text(&mut self) -> std::result::Result<Option<String>, ClipboardFailure> {
            if self.behavior == FakeClipboardBehavior::ReadFails {
                return Err(ClipboardFailure::Read {
                    message: "clipboard read failed".to_owned(),
                });
            }

            Ok(self.current.clone())
        }

        fn write_text(&mut self, text: &str) -> std::result::Result<(), ClipboardFailure> {
            if self.behavior == FakeClipboardBehavior::WriteFails {
                return Err(ClipboardFailure::Write {
                    message: "clipboard write failed".to_owned(),
                });
            }

            self.current = Some(text.to_owned());
            self.writes.push(text.to_owned());
            Ok(())
        }

        fn restore_text(&mut self, previous: Option<&str>) -> std::result::Result<(), ClipboardFailure> {
            self.restores.push(previous.map(std::borrow::ToOwned::to_owned));

            if self.behavior == FakeClipboardBehavior::RestoreFails {
                return Err(ClipboardFailure::Restore {
                    message: "clipboard restore failed".to_owned(),
                });
            }

            self.current = previous.map(std::borrow::ToOwned::to_owned);
            Ok(())
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum FakePasteBehavior {
        Success,
        Unavailable,
        TriggerFails,
    }

    #[derive(Debug, Clone)]
    struct FakePaste {
        behavior: FakePasteBehavior,
        calls: usize,
    }

    impl FakePaste {
        fn new(behavior: FakePasteBehavior) -> Self {
            Self { behavior, calls: 0 }
        }
    }

    impl PastePort for FakePaste {
        fn paste_clipboard(&mut self) -> std::result::Result<(), PasteFailure> {
            self.calls += 1;

            match self.behavior {
                FakePasteBehavior::Success => Ok(()),
                FakePasteBehavior::Unavailable => Err(PasteFailure::Unavailable),
                FakePasteBehavior::TriggerFails => Err(PasteFailure::Trigger {
                    message: "paste trigger failed".to_owned(),
                }),
            }
        }
    }

    fn transcript_fixture() -> Transcript {
        Transcript::new("hello output boundary").expect("fixture transcript should be valid")
    }

    #[test]
    fn clipboard_only_delivery_writes_without_paste() {
        let clipboard = FakeClipboard::healthy();
        let paste = FakePaste::new(FakePasteBehavior::Success);
        let mut sink = ClipboardPastingSink::new(clipboard, paste);

        let outcome = sink
            .deliver(&transcript_fixture(), DeliveryRequest::clipboard_only())
            .expect("clipboard-only delivery should succeed");

        assert_eq!(outcome.method, DeliveryMethod::ClipboardOnly);
        assert_eq!(outcome.restore_status, ClipboardRestoreStatus::NotRequested);
        assert_eq!(sink.clipboard.writes, vec!["hello output boundary".to_owned()]);
        assert_eq!(sink.paste.calls, 0);
    }

    #[test]
    fn paste_delivery_restores_clipboard_on_success() {
        let clipboard = FakeClipboard::healthy();
        let paste = FakePaste::new(FakePasteBehavior::Success);
        let mut sink = ClipboardPastingSink::new(clipboard, paste);

        let outcome = sink
            .deliver(&transcript_fixture(), DeliveryRequest::paste(true))
            .expect("paste delivery should succeed");

        assert_eq!(outcome.method, DeliveryMethod::ClipboardPaste);
        assert_eq!(outcome.restore_status, ClipboardRestoreStatus::Restored);
        assert_eq!(sink.paste.calls, 1);
        assert_eq!(sink.clipboard.restores, vec![Some("existing clipboard".to_owned())]);
        assert_eq!(sink.clipboard.current, Some("existing clipboard".to_owned()));
    }

    #[test]
    fn paste_unavailable_falls_back_to_clipboard() {
        let clipboard = FakeClipboard::healthy();
        let paste = FakePaste::new(FakePasteBehavior::Unavailable);
        let mut sink = ClipboardPastingSink::new(clipboard, paste);

        let outcome = sink
            .deliver(&transcript_fixture(), DeliveryRequest::paste(true))
            .expect("clipboard fallback should succeed");

        assert_eq!(outcome.method, DeliveryMethod::ClipboardFallback);
        assert_eq!(outcome.restore_status, ClipboardRestoreStatus::NotRequested);
        assert_eq!(sink.paste.calls, 1);
        assert_eq!(sink.clipboard.current, Some("hello output boundary".to_owned()));
    }

    #[test]
    fn paste_trigger_failure_is_reported() {
        let clipboard = FakeClipboard::healthy();
        let paste = FakePaste::new(FakePasteBehavior::TriggerFails);
        let mut sink = ClipboardPastingSink::new(clipboard, paste);

        let error = sink
            .deliver(&transcript_fixture(), DeliveryRequest::paste(false))
            .expect_err("paste trigger failure should be surfaced");

        assert_eq!(
            error,
            OutputError::Paste(PasteFailure::Trigger {
                message: "paste trigger failed".to_owned(),
            })
        );
    }

    #[test]
    fn restore_failure_returns_degraded_success() {
        let clipboard = FakeClipboard::with_behavior(FakeClipboardBehavior::RestoreFails);
        let paste = FakePaste::new(FakePasteBehavior::Success);
        let mut sink = ClipboardPastingSink::new(clipboard, paste);

        let outcome = sink
            .deliver(&transcript_fixture(), DeliveryRequest::paste(true))
            .expect("restore failure should still return success");

        assert_eq!(outcome.method, DeliveryMethod::ClipboardPaste);
        assert_eq!(
            outcome.restore_status,
            ClipboardRestoreStatus::Failed {
                message: "failed to restore clipboard: clipboard restore failed".to_owned(),
            }
        );
    }

    #[test]
    fn clipboard_read_failure_is_reported() {
        let clipboard = FakeClipboard::with_behavior(FakeClipboardBehavior::ReadFails);
        let paste = FakePaste::new(FakePasteBehavior::Success);
        let mut sink = ClipboardPastingSink::new(clipboard, paste);

        let error = sink
            .deliver(&transcript_fixture(), DeliveryRequest::paste(true))
            .expect_err("clipboard read failure should be surfaced");

        assert_eq!(
            error,
            OutputError::Clipboard(ClipboardFailure::Read {
                message: "clipboard read failed".to_owned(),
            })
        );
    }

    #[test]
    fn clipboard_write_failure_is_reported() {
        let clipboard = FakeClipboard::with_behavior(FakeClipboardBehavior::WriteFails);
        let paste = FakePaste::new(FakePasteBehavior::Success);
        let mut sink = ClipboardPastingSink::new(clipboard, paste);

        let error = sink
            .deliver(&transcript_fixture(), DeliveryRequest::clipboard_only())
            .expect_err("clipboard write failure should be surfaced");

        assert_eq!(
            error,
            OutputError::Clipboard(ClipboardFailure::Write {
                message: "clipboard write failed".to_owned(),
            })
        );
    }
}
