use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, SizedSample, Stream, StreamConfig};

use crate::capture::CapturedChunk;
use crate::error::CpalRecorderError;
use crate::format::{AudioFormat, NORMALIZED_CHANNELS, NORMALIZED_SAMPLE_RATE_HZ};
use crate::normalize::{NormalizedAudio, normalize};
use crate::session::RecordingSession;

/// Minimal CPAL-backed recorder for the app-level press-to-record flow.
///
/// This adapter intentionally keeps the contract narrow: it captures from the
/// current default input device, accepts the best available mono-capable input
/// format, and normalizes it into the existing `NormalizedAudio` boundary type.
/// Richer device selection and higher-quality DSP remain deliberately deferred.
pub struct CpalRecorder {
    stream: Option<Stream>,
    state: Option<Arc<Mutex<CaptureState>>>,
}

impl CpalRecorder {
    pub fn new() -> Self {
        Self {
            stream: None,
            state: None,
        }
    }

    pub fn start_recording(&mut self) -> Result<(), CpalRecorderError> {
        if self.stream.is_some() {
            return Err(CpalRecorderError::AlreadyRecording);
        }

        let host = cpal::default_host();
        let device = host.default_input_device().ok_or(CpalRecorderError::NoInputDevice)?;
        let selected = select_supported_config(&device)?;
        let session_format = AudioFormat::new(selected.config.sample_rate, NORMALIZED_CHANNELS)
            .map_err(CpalRecorderError::unsupported_input_config)?;
        let state = Arc::new(Mutex::new(CaptureState::new(RecordingSession::new(session_format))));

        let stream = build_stream(&device, &selected, Arc::clone(&state))?;
        stream.play().map_err(CpalRecorderError::play_stream)?;

        self.stream = Some(stream);
        self.state = Some(state);
        Ok(())
    }

    pub fn stop_recording(&mut self) -> Result<NormalizedAudio, CpalRecorderError> {
        let state = self.state.take().ok_or(CpalRecorderError::NotRecording)?;
        let stream = self.stream.take().ok_or(CpalRecorderError::NotRecording)?;
        drop(stream);

        let mut state = state
            .lock()
            .map_err(|_| CpalRecorderError::capture("capture state mutex was poisoned"))?;

        if let Some(error) = state.runtime_error.take() {
            return Err(error);
        }

        let session = state.session.take().ok_or(CpalRecorderError::NotRecording)?;
        let captured = session.finish()?;
        normalize(captured).map_err(CpalRecorderError::from)
    }

    pub fn is_recording(&self) -> bool {
        self.stream.is_some()
    }
}

impl Default for CpalRecorder {
    fn default() -> Self {
        Self::new()
    }
}

struct CaptureState {
    session: Option<RecordingSession>,
    runtime_error: Option<CpalRecorderError>,
}

impl CaptureState {
    fn new(session: RecordingSession) -> Self {
        Self {
            session: Some(session),
            runtime_error: None,
        }
    }
}

struct InputStreamConfig {
    config: StreamConfig,
    sample_format: SampleFormat,
    input_channels: u16,
}

fn select_supported_config(device: &cpal::Device) -> Result<InputStreamConfig, CpalRecorderError> {
    let supported_configs = device
        .supported_input_configs()
        .map_err(CpalRecorderError::supported_input_configs)?;

    let mut best: Option<(u8, u16, InputStreamConfig)> = None;

    for supported in supported_configs {
        let min_rate = supported.min_sample_rate();
        let max_rate = supported.max_sample_rate();

        let sample_format = supported.sample_format();
        let input_channels = supported.channels();
        let selected_rate = if (min_rate..=max_rate).contains(&NORMALIZED_SAMPLE_RATE_HZ) {
            NORMALIZED_SAMPLE_RATE_HZ
        } else if NORMALIZED_SAMPLE_RATE_HZ < min_rate {
            min_rate
        } else {
            max_rate
        };
        let config = supported.with_sample_rate(selected_rate).into();
        let rank = sample_format_rank(sample_format);
        let candidate = InputStreamConfig {
            config,
            sample_format,
            input_channels,
        };

        let replace = match &best {
            Some((best_rank, best_channels, _)) => (rank, input_channels) < (*best_rank, *best_channels),
            None => true,
        };

        if replace {
            best = Some((rank, input_channels, candidate));
        }
    }

    best.map(|(_, _, candidate)| candidate).ok_or_else(|| {
        CpalRecorderError::unsupported_input_config("default device did not expose any usable input config")
    })
}

fn sample_format_rank(sample_format: SampleFormat) -> u8 {
    match sample_format {
        SampleFormat::F32 => 0,
        SampleFormat::I16 => 1,
        SampleFormat::U16 => 2,
        _ => 3,
    }
}

fn build_stream(
    device: &cpal::Device,
    selected: &InputStreamConfig,
    state: Arc<Mutex<CaptureState>>,
) -> Result<Stream, CpalRecorderError> {
    match selected.sample_format {
        SampleFormat::F32 => build_typed_input_stream::<f32, _>(device, selected, state, mix_to_mono_f32),
        SampleFormat::I16 => build_typed_input_stream::<i16, _>(device, selected, state, convert_i16_to_mono),
        SampleFormat::U16 => build_typed_input_stream::<u16, _>(device, selected, state, convert_u16_to_mono),
        other => Err(CpalRecorderError::unsupported_input_config(format!(
            "sample format {other:?} is not supported yet"
        ))),
    }
}

fn build_typed_input_stream<T, F>(
    device: &cpal::Device,
    selected: &InputStreamConfig,
    state: Arc<Mutex<CaptureState>>,
    convert: F,
) -> Result<Stream, CpalRecorderError>
where
    T: SizedSample,
    F: Fn(&[T], u16) -> Result<Vec<f32>, CpalRecorderError> + Send + Copy + 'static,
{
    let callback_state = Arc::clone(&state);
    let input_channels = selected.input_channels;

    device
        .build_input_stream(
            &selected.config,
            move |data: &[T], _| match convert(data, input_channels) {
                Ok(mono) => push_mono_chunk(&callback_state, mono),
                Err(error) => store_runtime_error(&callback_state, error),
            },
            stream_error_handler(&state),
            None,
        )
        .map_err(CpalRecorderError::build_stream)
}

fn stream_error_handler(state: &Arc<Mutex<CaptureState>>) -> impl FnMut(cpal::StreamError) + Send + 'static {
    let error_state = Arc::clone(state);
    move |error| store_runtime_error(&error_state, CpalRecorderError::capture(error))
}

fn convert_i16_to_mono(data: &[i16], input_channels: u16) -> Result<Vec<f32>, CpalRecorderError> {
    let converted: Vec<f32> = data.iter().map(|sample| f32::from(*sample) / 32_768.0).collect();
    mix_to_mono_f32(&converted, input_channels)
}

fn convert_u16_to_mono(data: &[u16], input_channels: u16) -> Result<Vec<f32>, CpalRecorderError> {
    let converted: Vec<f32> = data
        .iter()
        .map(|sample| (f32::from(*sample) / f32::from(u16::MAX)) * 2.0 - 1.0)
        .collect();
    mix_to_mono_f32(&converted, input_channels)
}

fn mix_to_mono_f32(data: &[f32], input_channels: u16) -> Result<Vec<f32>, CpalRecorderError> {
    let channels = usize::from(input_channels);
    if channels == 0 {
        return Err(CpalRecorderError::capture("input channel count must be greater than zero"));
    }

    if !data.len().is_multiple_of(channels) {
        return Err(CpalRecorderError::capture(format!(
            "input sample count {} is not aligned to channel count {}",
            data.len(),
            input_channels
        )));
    }

    if channels == 1 {
        return Ok(data.to_vec());
    }

    let mut mono = Vec::with_capacity(data.len() / channels);
    for frame in data.chunks_exact(channels) {
        let frame_sum: f32 = frame.iter().copied().sum();
        mono.push(frame_sum / (channels as f32));
    }

    Ok(mono)
}

fn push_mono_chunk(state: &Arc<Mutex<CaptureState>>, mono: Vec<f32>) {
    let mut state = match state.lock() {
        Ok(state) => state,
        Err(_) => return,
    };

    if state.runtime_error.is_some() {
        return;
    }

    let Some(session) = state.session.as_mut() else {
        state.runtime_error = Some(CpalRecorderError::capture("recording session was already closed"));
        return;
    };

    let format = session.format();

    if let Err(error) = session.push_chunk(CapturedChunk::new_unchecked(format, mono)) {
        state.runtime_error = Some(CpalRecorderError::Session(error));
    }
}

fn store_runtime_error(state: &Arc<Mutex<CaptureState>>, error: CpalRecorderError) {
    if let Ok(mut state) = state.lock()
        && state.runtime_error.is_none()
    {
        state.runtime_error = Some(error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_recorder_is_idle() {
        let recorder = CpalRecorder::new();

        assert!(!recorder.is_recording());
    }

    #[test]
    fn stop_without_start_fails() {
        let mut recorder = CpalRecorder::new();

        assert_eq!(recorder.stop_recording(), Err(CpalRecorderError::NotRecording));
    }

    #[test]
    fn mono_input_passes_through_unchanged() {
        let mono = mix_to_mono_f32(&[0.1, -0.2, 0.3], 1).expect("mono mixing should succeed");

        assert_eq!(mono, vec![0.1, -0.2, 0.3]);
    }

    #[test]
    fn stereo_input_is_averaged_to_mono() {
        let mono = mix_to_mono_f32(&[1.0, -1.0, 0.5, 0.0], 2).expect("stereo mixing should succeed");

        assert_eq!(mono, vec![0.0, 0.25]);
    }

    #[test]
    fn misaligned_input_reports_error() {
        let error = mix_to_mono_f32(&[0.1, 0.2, 0.3], 2).expect_err("misaligned input should fail");

        assert_eq!(
            error,
            CpalRecorderError::Capture {
                message: "input sample count 3 is not aligned to channel count 2".to_owned(),
            }
        );
    }

    #[test]
    fn push_mono_chunk_records_samples_into_session() {
        let format = AudioFormat::new(48_000, 1).expect("capture format should build");
        let state = Arc::new(Mutex::new(CaptureState::new(RecordingSession::new(format))));

        push_mono_chunk(&state, vec![0.1, -0.1]);

        let state = state.lock().expect("capture state mutex should not be poisoned");
        let session = state.session.as_ref().expect("session should still exist");
        assert_eq!(session.format().sample_rate_hz(), 48_000);
        assert_eq!(session.sample_count(), 2);
        assert!(state.runtime_error.is_none());
    }
}
