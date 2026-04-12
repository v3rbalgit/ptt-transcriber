use thiserror::Error;

use crate::format::AudioFormat;

/// Structural problems in captured audio data that should be surfaced before
/// later stages try to interpret the sample buffer.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum AudioDataError {
    #[error("audio format sample rate must be greater than zero")]
    InvalidSampleRate,
    #[error("audio format channel count must be greater than zero")]
    InvalidChannelCount,
    #[error("audio sample buffer must not be empty")]
    EmptySamples,
    #[error("sample count {sample_count} is not aligned to channel count {channels}")]
    MisalignedSampleCount { sample_count: usize, channels: u16 },
}

/// Errors emitted while assembling one hold-to-record interaction.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum RecordingSessionError {
    #[error(transparent)]
    InvalidData(#[from] AudioDataError),
    #[error("chunk format {actual:?} does not match recording session format {expected:?}")]
    ChunkFormatMismatch { expected: AudioFormat, actual: AudioFormat },
    #[error("recording session finished without any captured audio")]
    EmptyCapture,
}

/// Errors emitted by the CPAL-backed recorder adapter.
#[derive(Debug, Error, PartialEq)]
pub enum CpalRecorderError {
    #[error("recording is already in progress")]
    AlreadyRecording,
    #[error("recording is not active")]
    NotRecording,
    #[error("no default input device is available")]
    NoInputDevice,
    #[error("failed to query supported input configs: {message}")]
    SupportedInputConfigs { message: String },
    #[error("no supported input config is usable: {message}")]
    UnsupportedInputConfig { message: String },
    #[error("failed to build input stream: {message}")]
    BuildStream { message: String },
    #[error("failed to start input stream: {message}")]
    PlayStream { message: String },
    #[error("recording callback failed: {message}")]
    Capture { message: String },
    #[error(transparent)]
    Session(#[from] RecordingSessionError),
    #[error(transparent)]
    Normalization(#[from] NormalizationError),
}

impl CpalRecorderError {
    pub(crate) fn supported_input_configs(error: impl ToString) -> Self {
        Self::SupportedInputConfigs {
            message: error.to_string(),
        }
    }

    pub(crate) fn unsupported_input_config(error: impl ToString) -> Self {
        Self::UnsupportedInputConfig {
            message: error.to_string(),
        }
    }

    pub(crate) fn build_stream(error: impl ToString) -> Self {
        Self::BuildStream {
            message: error.to_string(),
        }
    }

    pub(crate) fn play_stream(error: impl ToString) -> Self {
        Self::PlayStream {
            message: error.to_string(),
        }
    }

    pub(crate) fn capture(error: impl ToString) -> Self {
        Self::Capture {
            message: error.to_string(),
        }
    }
}

/// Errors emitted while converting captured audio into the canonical backend
/// contract.
#[derive(Debug, Error, PartialEq)]
pub enum NormalizationError {
    #[error(transparent)]
    InvalidData(#[from] AudioDataError),
    #[error("normalized audio requires channel count {expected_channels} but got {actual_channels}")]
    UnsupportedChannelCount {
        expected_channels: u16,
        actual_channels: u16,
    },
    #[error("sample at index {index} is not finite")]
    NonFiniteSample { index: usize },
    #[error("sample at index {index} is outside the accepted capture tolerance [-1.5, 1.5]: {value}")]
    SampleOutOfRange { index: usize, value: f32 },
}
