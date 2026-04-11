use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt;
use ptt_config::{AccelerationPreference, TranscriptionConfig};
use sha1::{Digest, Sha1};
use tokio::io::AsyncWriteExt;

use crate::error::{Result, TranscriptionError};

#[cfg(feature = "whisper-backend")]
use crate::WhisperTranscriber;

const WHISPER_CPP_BASE_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";

/// Readiness state for the local Whisper model artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelReadiness {
    Ready { path: PathBuf },
    Missing { path: PathBuf, download_url: String },
    Corrupted { path: PathBuf, reason: String },
}

/// Owns local model acquisition and readiness probing for the Whisper backend.
#[derive(Debug, Clone)]
pub struct WhisperModelManager {
    model_path: PathBuf,
    download_url: String,
    expected_sha1: &'static str,
    max_download_bytes: u64,
}

impl WhisperModelManager {
    pub fn new(config: &TranscriptionConfig) -> Self {
        let model_path = config.resolved_model_path();
        let file_name = model_path
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| "model.bin".to_owned());

        Self {
            model_path,
            download_url: format!("{WHISPER_CPP_BASE_URL}/{file_name}"),
            expected_sha1: config
                .expected_model_sha1()
                .expect("transcription config should be validated before use"),
            max_download_bytes: config
                .max_model_download_bytes()
                .expect("transcription config should be validated before use"),
        }
    }

    #[cfg(test)]
    fn with_download_url(mut self, url: String) -> Self {
        self.download_url = url;
        self
    }

    pub fn model_path(&self) -> &Path {
        &self.model_path
    }

    pub fn partial_download_path(&self) -> PathBuf {
        let file_name = self
            .model_path
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| "model.bin".to_owned());

        self.model_path.with_file_name(format!("{file_name}.part"))
    }

    pub fn download_url(&self) -> String {
        self.download_url.clone()
    }

    /// Lightweight readiness check: file existence + SHA-1 checksum.
    ///
    /// This deliberately avoids loading the model into memory (150–300ms) so it
    /// can run cheaply at startup. Full model load happens when the transcriber
    /// is actually constructed.
    pub fn probe(&self) -> ModelReadiness {
        if !self.model_path.is_file() {
            return ModelReadiness::Missing {
                path: self.model_path.clone(),
                download_url: self.download_url(),
            };
        }

        match self.verify_file_sha1(&self.model_path) {
            Ok(true) => ModelReadiness::Ready {
                path: self.model_path.clone(),
            },
            Ok(false) => ModelReadiness::Corrupted {
                path: self.model_path.clone(),
                reason: "SHA-1 checksum mismatch".to_owned(),
            },
            Err(error) => ModelReadiness::Corrupted {
                path: self.model_path.clone(),
                reason: error.to_string(),
            },
        }
    }

    #[cfg(feature = "whisper-backend")]
    /// Capability report for the current build and runtime preference.
    pub fn capability_report(
        &self,
        preference: AccelerationPreference,
    ) -> crate::BackendCapabilityReport {
        match WhisperTranscriber::new(&self.model_path, preference) {
            Ok(transcriber) => transcriber.capability_report().clone(),
            Err(_) => crate::BackendCapabilityReport {
                compiled_gpu_backend: None,
                preference,
                effective_execution: crate::EffectiveExecution::Cpu,
                fallback_reason: Some("model is not ready yet"),
            },
        }
    }

    /// Streams a file through SHA-1 in 64 KiB chunks, avoiding loading the
    /// entire model into RAM at once.
    fn verify_file_sha1(&self, path: &Path) -> std::result::Result<bool, std::io::Error> {
        let mut file = std::fs::File::open(path)?;
        let mut hasher = Sha1::new();
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let bytes_read = file.read(&mut buffer)?;
            if bytes_read == 0 {
                break;
            }
            hasher.update(&buffer[..bytes_read]);
        }
        let actual = Self::sha1_hex(&hasher.finalize());
        Ok(actual == self.expected_sha1)
    }

    fn sha1_hex(bytes: &[u8]) -> String {
        let mut output = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            use std::fmt::Write as _;
            let _ = write!(&mut output, "{byte:02x}");
        }
        output
    }

    fn report_progress(bytes_downloaded: u64, max_download_bytes: u64) {
        eprintln!(
            "ptt-transcription: downloading whisper model ({bytes_downloaded}/{max_download_bytes} bytes)"
        );
    }

    #[cfg(not(target_os = "windows"))]
    async fn sync_parent_directory(&self) -> Result<()> {
        if let Some(parent) = self.model_path.parent() {
            tokio::fs::File::open(parent)
                .await
                .map_err(|error| TranscriptionError::ModelDownloadFailed {
                    url: self.download_url(),
                    message: error.to_string(),
                })?
                .sync_all()
                .await
                .map_err(|error| TranscriptionError::ModelDownloadFailed {
                    url: self.download_url(),
                    message: error.to_string(),
                })?;
        }

        Ok(())
    }

    #[cfg(target_os = "windows")]
    async fn sync_parent_directory(&self) -> Result<()> {
        Ok(())
    }

    pub async fn cleanup_partial_download(&self) -> Result<()> {
        let partial_path = self.partial_download_path();
        match tokio::fs::remove_file(&partial_path).await {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(TranscriptionError::ModelDownloadFailed {
                    url: self.download_url(),
                    message: error.to_string(),
                });
            }
        }

        Ok(())
    }

    pub async fn ensure_downloaded(&self) -> Result<PathBuf> {
        if let Some(parent) = self.model_path.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|error| {
                TranscriptionError::ModelDownloadFailed {
                    url: self.download_url(),
                    message: error.to_string(),
                }
            })?;
        }

        self.cleanup_partial_download().await?;

        match self.probe() {
            ModelReadiness::Ready { .. } => return Ok(self.model_path.clone()),
            ModelReadiness::Corrupted { .. } => {
                tokio::fs::remove_file(&self.model_path)
                    .await
                    .map_err(|error| TranscriptionError::ModelDownloadFailed {
                        url: self.download_url(),
                        message: error.to_string(),
                    })?;
            }
            ModelReadiness::Missing { .. } => {}
        }

        let partial_path = self.partial_download_path();
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(300))
            .build()
            .map_err(|error| TranscriptionError::ModelDownloadFailed {
                url: self.download_url(),
                message: error.to_string(),
            })?;

        let response = client
            .get(self.download_url())
            .send()
            .await
            .map_err(|error| TranscriptionError::ModelDownloadFailed {
                url: self.download_url(),
                message: error.to_string(),
            })?
            .error_for_status()
            .map_err(|error| TranscriptionError::ModelDownloadFailed {
                url: self.download_url(),
                message: error.to_string(),
            })?;

        if let Some(content_length) = response.content_length() {
            if content_length > self.max_download_bytes {
                return Err(TranscriptionError::ModelIntegrityFailed {
                    message: format!(
                        "downloaded model exceeds size budget: {content_length} > {}",
                        self.max_download_bytes
                    ),
                });
            }
        }

        let mut file = tokio::fs::File::create(&partial_path)
            .await
            .map_err(|error| TranscriptionError::ModelDownloadFailed {
                url: self.download_url(),
                message: error.to_string(),
            })?;

        let mut stream = response.bytes_stream();
        let mut hasher = Sha1::new();
        let mut bytes_downloaded = 0_u64;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|error| TranscriptionError::ModelDownloadFailed {
                url: self.download_url(),
                message: error.to_string(),
            })?;

            bytes_downloaded =
                bytes_downloaded.saturating_add(u64::try_from(chunk.len()).unwrap_or(u64::MAX));
            if bytes_downloaded > self.max_download_bytes {
                let _ = tokio::fs::remove_file(&partial_path).await;
                return Err(TranscriptionError::ModelIntegrityFailed {
                    message: format!(
                        "downloaded model exceeded size budget after {} bytes",
                        bytes_downloaded
                    ),
                });
            }
            Self::report_progress(bytes_downloaded, self.max_download_bytes);
            hasher.update(&chunk);

            file.write_all(&chunk).await.map_err(|error| {
                TranscriptionError::ModelDownloadFailed {
                    url: self.download_url(),
                    message: error.to_string(),
                }
            })?;
        }

        let actual_sha1 = Self::sha1_hex(&hasher.finalize());
        if actual_sha1 != self.expected_sha1 {
            let _ = tokio::fs::remove_file(&partial_path).await;
            return Err(TranscriptionError::ModelIntegrityFailed {
                message: format!("expected SHA1 {}, got {}", self.expected_sha1, actual_sha1),
            });
        }

        file.flush()
            .await
            .map_err(|error| TranscriptionError::ModelDownloadFailed {
                url: self.download_url(),
                message: error.to_string(),
            })?;
        file.sync_all()
            .await
            .map_err(|error| TranscriptionError::ModelDownloadFailed {
                url: self.download_url(),
                message: error.to_string(),
            })?;
        drop(file);

        tokio::fs::rename(&partial_path, &self.model_path)
            .await
            .map_err(|error| TranscriptionError::ModelDownloadFailed {
                url: self.download_url(),
                message: error.to_string(),
            })?;
        self.sync_parent_directory().await?;

        Ok(self.model_path.clone())
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use ptt_config::{TranscriptionBackend, TranscriptionConfig};

    use super::*;

    fn unique_models_dir() -> PathBuf {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after unix epoch")
            .as_nanos();

        std::env::temp_dir().join(format!("ptt-models-{timestamp}"))
    }

    fn manager_fixture(model: &str) -> WhisperModelManager {
        let config = TranscriptionConfig {
            backend: TranscriptionBackend::Local,
            model: model.to_owned(),
            model_directory: unique_models_dir(),
            gpu: ptt_config::GpuConfig::default(),
        };

        WhisperModelManager::new(&config)
    }

    #[test]
    fn probe_reports_missing_model_when_file_is_absent() {
        let manager = manager_fixture("ggml-base.en-q5_0.bin");

        assert!(matches!(manager.probe(), ModelReadiness::Missing { .. }));
    }

    #[test]
    fn partial_download_path_uses_part_suffix() {
        let manager = manager_fixture("ggml-base.en-q5_0.bin");

        assert_eq!(
            manager
                .partial_download_path()
                .file_name()
                .expect("partial path should have filename"),
            "ggml-base.en-q5_0.bin.part"
        );
    }

    #[test]
    fn download_url_uses_model_filename() {
        let manager = manager_fixture("ggml-base.en-q5_0.bin");

        assert_eq!(
            manager.download_url(),
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en-q5_0.bin"
        );
    }

    #[test]
    fn probe_reports_corrupted_for_invalid_existing_file() {
        let manager = manager_fixture("ggml-base.en-q5_0.bin");

        if let Some(parent) = manager.model_path().parent() {
            std::fs::create_dir_all(parent).expect("test should create parent directory");
        }
        std::fs::write(manager.model_path(), b"not-a-model")
            .expect("test should write invalid model file");

        assert!(matches!(manager.probe(), ModelReadiness::Corrupted { .. }));
    }

    #[tokio::test]
    async fn cleanup_partial_download_removes_stale_part_file() {
        let manager = manager_fixture("ggml-base.en-q5_0.bin");
        let partial_path = manager.partial_download_path();

        if let Some(parent) = partial_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .expect("test should create parent directory");
        }

        tokio::fs::write(&partial_path, b"partial")
            .await
            .expect("test should create partial file");

        manager
            .cleanup_partial_download()
            .await
            .expect("cleanup should succeed");

        assert!(!partial_path.exists());
    }

    #[test]
    fn probe_reports_ready_when_sha1_matches() {
        let manager = manager_fixture("ggml-base.en-q5_0.bin");

        if let Some(parent) = manager.model_path().parent() {
            std::fs::create_dir_all(parent).expect("test should create parent directory");
        }

        let content = b"known-test-content-for-sha1-validation";
        let expected_sha1 = WhisperModelManager::sha1_hex(&{
            let mut hasher = Sha1::new();
            hasher.update(content);
            hasher.finalize()
        });

        let config = TranscriptionConfig {
            backend: TranscriptionBackend::Local,
            model: "ggml-base.en-q5_0.bin".to_owned(),
            model_directory: manager.model_path().parent().unwrap().to_owned(),
            gpu: ptt_config::GpuConfig::default(),
        };
        let mut manager = WhisperModelManager::new(&config);
        // expected_sha1 is &'static str; leak is acceptable in test-only code.
        manager.expected_sha1 = Box::leak(expected_sha1.into_boxed_str());

        std::fs::write(manager.model_path(), content).expect("test should write model file");

        assert!(matches!(manager.probe(), ModelReadiness::Ready { .. }));
    }

    #[tokio::test]
    async fn ensure_downloaded_fails_on_network_error() {
        let manager = manager_fixture("ggml-base.en-q5_0.bin")
            .with_download_url("http://127.0.0.1:1/unreachable-model.bin".to_owned());

        let result = manager.ensure_downloaded().await;
        assert!(result.is_err());

        let error = result.unwrap_err();
        assert!(
            matches!(error, TranscriptionError::ModelDownloadFailed { .. }),
            "expected ModelDownloadFailed, got: {error:?}"
        );
    }

    #[tokio::test]
    async fn ensure_downloaded_cleans_up_corrupted_file() {
        let manager = manager_fixture("ggml-base.en-q5_0.bin")
            .with_download_url("http://127.0.0.1:1/unreachable-model.bin".to_owned());

        if let Some(parent) = manager.model_path().parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .expect("test should create parent directory");
        }

        tokio::fs::write(manager.model_path(), b"corrupted-model-data")
            .await
            .expect("test should write corrupted model file");

        let result = manager.ensure_downloaded().await;
        assert!(result.is_err());

        assert!(
            !manager.model_path().exists(),
            "corrupted model file should be removed before download attempt"
        );
    }
}
