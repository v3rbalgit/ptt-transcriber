use std::sync::{Arc, Mutex};

use ptt_audio::{AudioFormat, CapturedAudio, NormalizedAudio, normalize};
use ptt_output::{DeliveryMethod, DeliveryMode, OutputError, OutputSink, TextInjectionFailure};
use ptt_transcription::{Transcriber, Transcript, TranscriptionError};

pub fn normalized_audio_fixture() -> NormalizedAudio {
    let format = AudioFormat::new(16_000, 1).expect("format should be valid");
    let captured = CapturedAudio::try_new(format, vec![0.0, 0.25, -0.25, 0.5]).expect("audio fixture should be valid");
    normalize(&captured).expect("audio should normalize")
}

#[derive(Debug, Clone, Copy)]
pub enum FakeTranscriberBehavior {
    Success,
    Failure,
}

pub struct FakeTranscriber {
    pub behavior: FakeTranscriberBehavior,
    pub calls: Arc<Mutex<usize>>,
    /// Captures the most recent value passed to `set_language` so live-apply
    /// tests can assert that the orchestrator forwarded the right value.
    pub last_language: Arc<Mutex<Option<String>>>,
}

impl FakeTranscriber {
    pub fn success(calls: Arc<Mutex<usize>>) -> Self {
        Self {
            behavior: FakeTranscriberBehavior::Success,
            calls,
            last_language: Arc::new(Mutex::new(None)),
        }
    }

    pub fn failure(calls: Arc<Mutex<usize>>) -> Self {
        Self {
            behavior: FakeTranscriberBehavior::Failure,
            calls,
            last_language: Arc::new(Mutex::new(None)),
        }
    }
}

impl Transcriber for FakeTranscriber {
    fn transcribe(&mut self, _audio: &NormalizedAudio) -> ptt_transcription::Result<Transcript> {
        let mut calls = self.calls.lock().expect("fake transcriber mutex should not be poisoned");
        *calls += 1;
        match self.behavior {
            FakeTranscriberBehavior::Success => Transcript::with_language("fake transcript", "sk"),
            FakeTranscriberBehavior::Failure => Err(TranscriptionError::BackendFailure {
                message: "transcriber failed".to_owned(),
            }),
        }
    }

    fn set_language(&mut self, language: &str) {
        let mut last = self
            .last_language
            .lock()
            .expect("fake transcriber language mutex should not be poisoned");
        *last = Some(language.to_owned());
    }
}

#[derive(Debug, Clone, Copy)]
pub enum FakeSinkBehavior {
    Success,
    Failure,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FakeSinkState {
    pub calls: usize,
    pub last_text: Option<String>,
}

pub struct FakeSink {
    pub behavior: FakeSinkBehavior,
    pub state: Arc<Mutex<FakeSinkState>>,
}

impl FakeSink {
    pub fn success(state: Arc<Mutex<FakeSinkState>>) -> Self {
        Self {
            behavior: FakeSinkBehavior::Success,
            state,
        }
    }

    pub fn failure(state: Arc<Mutex<FakeSinkState>>) -> Self {
        Self {
            behavior: FakeSinkBehavior::Failure,
            state,
        }
    }
}

impl OutputSink for FakeSink {
    fn deliver(
        &mut self,
        transcript: &Transcript,
        _mode: DeliveryMode,
    ) -> std::result::Result<DeliveryMethod, OutputError> {
        let mut state = self.state.lock().expect("fake sink mutex should not be poisoned");
        state.calls += 1;
        state.last_text = Some(transcript.text().to_owned());

        match self.behavior {
            FakeSinkBehavior::Success => Ok(DeliveryMethod::ClipboardOnly),
            FakeSinkBehavior::Failure => Err(OutputError::TextInjection(TextInjectionFailure::Failed {
                message: "delivery failed".to_owned(),
            })),
        }
    }
}
