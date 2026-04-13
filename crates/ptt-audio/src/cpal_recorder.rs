//! CPAL-backed audio recorder with pre-roll buffering.
//!
//! Maintains a continuously-running OS audio stream that feeds a circular
//! pre-roll buffer. When `start_recording()` is called, the pre-roll samples
//! are copied into a new `RecordingSession` so the transcript captures speech
//! that began slightly before the hotkey was pressed (400 ms look-back).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, SizedSample, Stream, StreamConfig};

use crate::capture::CapturedChunk;
use crate::error::CpalRecorderError;
use crate::format::{AudioFormat, NORMALIZED_CHANNELS, NORMALIZED_SAMPLE_RATE_HZ};
use crate::normalize::{NormalizedAudio, normalize};
use crate::session::RecordingSession;

/// Grace period after `start_recording()` to wait for at least one OS
/// audio callback before declaring the capture empty.
const INITIAL_CAPTURE_GRACE: Duration = Duration::from_millis(150);
/// Extra time after `stop_recording()` to collect any OS audio callback
/// that was in flight when the hotkey was released.
const POST_RELEASE_TAIL: Duration = Duration::from_millis(250);
/// How much audio to keep in the circular buffer before a recording starts.
const PRE_ROLL_DURATION: Duration = Duration::from_millis(400);
const CAPTURE_WAIT_POLL: Duration = Duration::from_millis(10);

/// Minimal CPAL-backed recorder for the app-level press-to-record flow.
///
/// This adapter intentionally keeps the contract narrow: it captures from the
/// current default input device, accepts the best available mono-capable input
/// format, and normalizes it into the existing `NormalizedAudio` boundary type.
/// Richer device selection and higher-quality DSP remain deliberately deferred.
pub struct CpalRecorder {
    stream: Option<Stream>,
    state: Option<Arc<Mutex<CaptureState>>>,
    capture_format: Option<AudioFormat>,
}

impl CpalRecorder {
    /// Creates a new idle recorder with no active stream.
    pub const fn new() -> Self {
        Self {
            stream: None,
            state: None,
            capture_format: None,
        }
    }

    /// Starts the OS audio stream and fills the pre-roll buffer without
    /// beginning a recording session. Call once during startup so the first
    /// hotkey press doesn't hit a cold-start gap.
    pub fn warmup_capture(&mut self) -> Result<(), CpalRecorderError> {
        self.ensure_stream_started().map(|_| ())
    }

    /// Begins a new recording session, seeding it with the pre-roll buffer.
    /// Fails if a session is already in progress.
    pub fn start_recording(&mut self) -> Result<(), CpalRecorderError> {
        self.ensure_stream_started()?;

        let state = self.state.as_ref().ok_or(CpalRecorderError::NotRecording)?;
        let mut state = state
            .lock()
            .map_err(|_| CpalRecorderError::capture("capture state mutex was poisoned"))?;

        if state.session.is_some() {
            return Err(CpalRecorderError::AlreadyRecording);
        }

        state.start_session();
        Ok(())
    }

    /// Ends the active session and returns normalized audio ready for
    /// transcription. Waits briefly for any in-flight OS audio callback
    /// (post-release tail) before finalizing the session.
    pub fn stop_recording(&mut self) -> Result<NormalizedAudio, CpalRecorderError> {
        let state = Arc::clone(self.state.as_ref().ok_or(CpalRecorderError::NotRecording)?);
        wait_for_initial_capture(&state, INITIAL_CAPTURE_GRACE, CAPTURE_WAIT_POLL);
        wait_for_post_release_tail(&state, POST_RELEASE_TAIL, CAPTURE_WAIT_POLL);

        let mut state = state
            .lock()
            .map_err(|_| CpalRecorderError::capture("capture state mutex was poisoned"))?;

        if let Some(error) = state.runtime_error.take() {
            return Err(error);
        }

        let session = state.session.take().ok_or(CpalRecorderError::NotRecording)?;
        let captured = session.finish()?;
        normalize(&captured).map_err(CpalRecorderError::from)
    }

    /// Whether a recording session is currently active.
    pub fn is_recording(&self) -> bool {
        self.state
            .as_ref()
            .and_then(|state| state.lock().ok().map(|state| state.session.is_some()))
            .unwrap_or(false)
    }

    fn ensure_stream_started(&mut self) -> Result<AudioFormat, CpalRecorderError> {
        if let Some(format) = self.capture_format {
            return Ok(format);
        }

        let host = cpal::default_host();
        let device = host.default_input_device().ok_or(CpalRecorderError::NoInputDevice)?;
        let selected = select_supported_config(&device)?;
        let capture_format = AudioFormat::new(selected.config.sample_rate, NORMALIZED_CHANNELS)
            .map_err(CpalRecorderError::unsupported_input_config)?;
        let pre_roll_capacity = pre_roll_capacity_samples(capture_format.sample_rate_hz(), PRE_ROLL_DURATION);
        let state = Arc::new(Mutex::new(CaptureState::new(capture_format, pre_roll_capacity)));

        let stream = build_stream(&device, &selected, &state)?;
        stream.play().map_err(CpalRecorderError::play_stream)?;

        self.capture_format = Some(capture_format);
        self.state = Some(state);
        self.stream = Some(stream);

        Ok(capture_format)
    }
}

fn wait_for_initial_capture(state: &Arc<Mutex<CaptureState>>, grace_period: Duration, poll_interval: Duration) {
    let deadline = Instant::now() + grace_period;

    while Instant::now() < deadline {
        let should_wait = match state.lock() {
            Ok(state) => {
                if state.runtime_error.is_some() {
                    return;
                }

                state.session.as_ref().is_some_and(RecordingSession::is_empty)
            }
            Err(_) => return,
        };

        if !should_wait {
            return;
        }

        std::thread::sleep(poll_interval);
    }
}

fn wait_for_post_release_tail(state: &Arc<Mutex<CaptureState>>, tail_duration: Duration, poll_interval: Duration) {
    let deadline = Instant::now() + tail_duration;

    while Instant::now() < deadline {
        let should_continue = match state.lock() {
            Ok(state) => state.runtime_error.is_none() && state.session.is_some(),
            Err(_) => false,
        };

        if !should_continue {
            return;
        }

        std::thread::sleep(poll_interval);
    }
}

impl Default for CpalRecorder {
    fn default() -> Self {
        Self::new()
    }
}

struct CaptureState {
    format: AudioFormat,
    session: Option<RecordingSession>,
    pre_roll_samples: VecDeque<f32>,
    pre_roll_capacity: usize,
    runtime_error: Option<CpalRecorderError>,
}

impl CaptureState {
    fn new(format: AudioFormat, pre_roll_capacity: usize) -> Self {
        Self {
            format,
            session: None,
            pre_roll_samples: VecDeque::with_capacity(pre_roll_capacity),
            pre_roll_capacity,
            runtime_error: None,
        }
    }

    fn start_session(&mut self) {
        let mut session = RecordingSession::new(self.format);
        if !self.pre_roll_samples.is_empty() {
            let pre_roll = self.pre_roll_samples.iter().copied().collect::<Vec<_>>();
            session
                .push_chunk(&CapturedChunk::new_unchecked(self.format, pre_roll))
                .expect("pre-roll samples should match the warmed capture format");
        }
        self.session = Some(session);
    }

    fn push_pre_roll_samples(&mut self, samples: &[f32]) {
        for sample in samples {
            if self.pre_roll_samples.len() == self.pre_roll_capacity {
                let _ = self.pre_roll_samples.pop_front();
            }
            self.pre_roll_samples.push_back(*sample);
        }
    }
}

const fn pre_roll_capacity_samples(sample_rate_hz: u32, duration: Duration) -> usize {
    ((sample_rate_hz as u128 * duration.as_millis()) / 1_000) as usize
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

const fn sample_format_rank(sample_format: SampleFormat) -> u8 {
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
    state: &Arc<Mutex<CaptureState>>,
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
    state: &Arc<Mutex<CaptureState>>,
    convert: F,
) -> Result<Stream, CpalRecorderError>
where
    T: SizedSample,
    F: Fn(&[T], u16) -> Result<Vec<f32>, CpalRecorderError> + Send + Copy + 'static,
{
    let callback_state = Arc::clone(state);
    let input_channels = selected.input_channels;

    device
        .build_input_stream(
            &selected.config,
            move |data: &[T], _| match convert(data, input_channels) {
                Ok(mono) => push_mono_chunk(&callback_state, mono),
                Err(error) => store_runtime_error(&callback_state, error),
            },
            stream_error_handler(state),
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
    let Ok(mut state) = state.lock() else {
        return;
    };

    if state.runtime_error.is_some() {
        return;
    }

    state.push_pre_roll_samples(&mono);

    let Some(session) = state.session.as_mut() else {
        return;
    };

    let format = session.format();

    if let Err(error) = session.push_chunk(&CapturedChunk::new_unchecked(format, mono)) {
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
    use std::thread;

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
        let state = Arc::new(Mutex::new(CaptureState::new(format, 8)));
        state
            .lock()
            .expect("capture state mutex should not be poisoned")
            .start_session();

        push_mono_chunk(&state, vec![0.1, -0.1]);

        let state = state.lock().expect("capture state mutex should not be poisoned");
        let session = state.session.as_ref().expect("session should still exist");
        assert_eq!(session.format().sample_rate_hz(), 48_000);
        assert_eq!(session.sample_count(), 2);
        assert!(state.runtime_error.is_none());
    }

    #[test]
    fn wait_for_initial_capture_allows_first_chunk_to_arrive() {
        let format = AudioFormat::new(48_000, 1).expect("capture format should build");
        let state = Arc::new(Mutex::new(CaptureState::new(format, 8)));
        state
            .lock()
            .expect("capture state mutex should not be poisoned")
            .start_session();
        let callback_state = Arc::clone(&state);

        let producer = thread::spawn(move || {
            thread::sleep(Duration::from_millis(20));
            push_mono_chunk(&callback_state, vec![0.1, -0.1]);
        });

        wait_for_initial_capture(&state, Duration::from_millis(100), Duration::from_millis(5));
        producer.join().expect("producer thread should finish");

        let state = state.lock().expect("capture state mutex should not be poisoned");
        let session = state.session.as_ref().expect("session should still exist");
        assert_eq!(session.sample_count(), 2);
    }

    #[test]
    fn wait_for_initial_capture_times_out_when_no_audio_arrives() {
        let format = AudioFormat::new(48_000, 1).expect("capture format should build");
        let state = Arc::new(Mutex::new(CaptureState::new(format, 8)));
        state
            .lock()
            .expect("capture state mutex should not be poisoned")
            .start_session();

        wait_for_initial_capture(&state, Duration::from_millis(20), Duration::from_millis(5));

        let state = state.lock().expect("capture state mutex should not be poisoned");
        let session = state.session.as_ref().expect("session should still exist");
        assert!(session.is_empty());
    }

    #[test]
    fn wait_for_post_release_tail_keeps_session_alive_for_trailing_chunk() {
        let format = AudioFormat::new(48_000, 1).expect("capture format should build");
        let state = Arc::new(Mutex::new(CaptureState::new(format, 8)));
        state
            .lock()
            .expect("capture state mutex should not be poisoned")
            .start_session();
        let callback_state = Arc::clone(&state);

        let producer = thread::spawn(move || {
            thread::sleep(Duration::from_millis(20));
            push_mono_chunk(&callback_state, vec![0.25, -0.25]);
        });

        wait_for_post_release_tail(&state, Duration::from_millis(80), Duration::from_millis(5));
        producer.join().expect("producer thread should finish");

        let state = state.lock().expect("capture state mutex should not be poisoned");
        let session = state.session.as_ref().expect("session should still exist");
        assert_eq!(session.sample_count(), 2);
    }

    #[test]
    fn start_session_seeds_recording_from_preroll_samples() {
        let format = AudioFormat::new(48_000, 1).expect("capture format should build");
        let mut state = CaptureState::new(format, 8);
        state.push_pre_roll_samples(&[0.1, 0.2, 0.3]);

        state.start_session();

        let session = state.session.as_ref().expect("session should exist");
        assert_eq!(session.sample_count(), 3);
    }

    #[test]
    fn preroll_buffer_keeps_only_most_recent_samples() {
        let format = AudioFormat::new(48_000, 1).expect("capture format should build");
        let mut state = CaptureState::new(format, 3);

        state.push_pre_roll_samples(&[0.1, 0.2, 0.3, 0.4]);

        assert_eq!(state.pre_roll_samples.iter().copied().collect::<Vec<_>>(), vec![0.2, 0.3, 0.4]);
    }

    #[test]
    fn idle_capture_updates_preroll_without_runtime_error() {
        let format = AudioFormat::new(48_000, 1).expect("capture format should build");
        let state = Arc::new(Mutex::new(CaptureState::new(format, 4)));

        push_mono_chunk(&state, vec![0.25, -0.25]);

        let state = state.lock().expect("capture state mutex should not be poisoned");
        assert!(state.session.is_none());
        assert!(state.runtime_error.is_none());
        assert_eq!(state.pre_roll_samples.iter().copied().collect::<Vec<_>>(), vec![0.25, -0.25]);
    }
}
