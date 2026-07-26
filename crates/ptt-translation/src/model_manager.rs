//! Verified acquisition of the local M2M100 CTranslate2 model.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt;
use ptt_config::TranslationConfig;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::{Result, TranslationError};

const MODEL_REPOSITORY: &str = "auralmira/m2m100-418M-ct2-int8";
const MODEL_REVISION: &str = "e205afefce2fd6933a1dca3b92b5063894f2f2bb";
const MODEL_BASE_URL: &str = "https://huggingface.co/auralmira/m2m100-418M-ct2-int8/resolve";
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const PROGRESS_INTERVAL_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
struct ModelArtifact {
    file_name: &'static str,
    sha256: &'static str,
    size_bytes: u64,
}

const MODEL_ARTIFACTS: &[ModelArtifact] = &[
    ModelArtifact {
        file_name: "config.json",
        sha256: "8f6496adfc930cbfecbe8281112197705c488fab47d34b4829b06d7f478909af",
        size_bytes: 223,
    },
    ModelArtifact {
        file_name: "model.bin",
        sha256: "137949450f9cf691f3c92084f14123e82d05ecb23ac3cd688308ce1a95214572",
        size_bytes: 490_667_752,
    },
    ModelArtifact {
        file_name: "sentencepiece.bpe.model",
        sha256: "d8f7c76ed2a5e0822be39f0a4f95a55eb19c78f4593ce609e2edbc2aea4d380a",
        size_bytes: 2_423_393,
    },
    ModelArtifact {
        file_name: "shared_vocabulary.json",
        sha256: "7eb5d0ff184c6095c7c10f9911c0aea492250abd12854f9c3d787c64b1c6397e",
        size_bytes: 2_796_509,
    },
];

/// Result of checking every required translation model artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslationModelReadiness {
    /// Every artifact exists and matches its pinned size and SHA-256.
    Ready {
        /// Verified CTranslate2 model directory.
        path: PathBuf,
    },
    /// At least one artifact is missing.
    Missing {
        /// Missing artifact path.
        path: PathBuf,
    },
    /// An artifact exists but failed integrity verification.
    Corrupted {
        /// Corrupted artifact path.
        path: PathBuf,
        /// Description of the mismatch or read failure.
        reason: String,
    },
}

/// Manages the immutable, MIT-licensed M2M100 418M int8 model bundle.
#[derive(Debug, Clone)]
pub struct TranslationModelManager {
    model_directory: PathBuf,
}

impl TranslationModelManager {
    /// Creates a manager using the configured translation model cache.
    pub fn new(config: &TranslationConfig) -> Self {
        Self {
            model_directory: config.model_directory().to_path_buf(),
        }
    }

    /// Pinned upstream-derived model repository.
    pub const fn model_repository() -> &'static str {
        MODEL_REPOSITORY
    }

    /// Immutable model repository revision used for every download.
    pub const fn model_revision() -> &'static str {
        MODEL_REVISION
    }

    /// Local directory containing the CTranslate2 model bundle.
    pub fn model_directory(&self) -> &Path {
        &self.model_directory
    }

    fn artifact_path(&self, artifact: ModelArtifact) -> PathBuf {
        self.model_directory.join(artifact.file_name)
    }

    fn partial_path(&self, artifact: ModelArtifact) -> PathBuf {
        self.model_directory.join(format!("{}.part", artifact.file_name))
    }

    fn artifact_url(artifact: ModelArtifact) -> String {
        format!("{MODEL_BASE_URL}/{MODEL_REVISION}/{}", artifact.file_name)
    }

    /// Checks all cached artifacts without initializing CTranslate2.
    pub fn probe(&self) -> TranslationModelReadiness {
        for artifact in MODEL_ARTIFACTS {
            let path = self.artifact_path(*artifact);
            if !path.is_file() {
                return TranslationModelReadiness::Missing { path };
            }

            let metadata = match path.metadata() {
                Ok(metadata) => metadata,
                Err(error) => {
                    return TranslationModelReadiness::Corrupted {
                        path,
                        reason: error.to_string(),
                    };
                }
            };
            if metadata.len() != artifact.size_bytes {
                return TranslationModelReadiness::Corrupted {
                    path,
                    reason: format!("size mismatch: expected {} bytes, got {}", artifact.size_bytes, metadata.len()),
                };
            }

            match verify_sha256(&path, artifact.sha256) {
                Ok(true) => {}
                Ok(false) => {
                    return TranslationModelReadiness::Corrupted {
                        path,
                        reason: "SHA-256 checksum mismatch".to_owned(),
                    };
                }
                Err(error) => {
                    return TranslationModelReadiness::Corrupted {
                        path,
                        reason: error.to_string(),
                    };
                }
            }
        }

        TranslationModelReadiness::Ready {
            path: self.model_directory.clone(),
        }
    }

    /// Removes stale partial artifacts left by an interrupted download.
    pub async fn cleanup_partial_downloads(&self) -> Result<()> {
        for artifact in MODEL_ARTIFACTS {
            let partial_path = self.partial_path(*artifact);
            match tokio::fs::remove_file(&partial_path).await {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(TranslationError::model_download_failed(Self::artifact_url(*artifact), error));
                }
            }
        }

        Ok(())
    }

    /// Downloads missing or corrupted artifacts, verifying exact size and
    /// SHA-256 before atomically moving each file into the model directory.
    pub async fn ensure_downloaded(&self) -> Result<PathBuf> {
        tokio::fs::create_dir_all(&self.model_directory)
            .await
            .map_err(|error| TranslationError::model_download_failed(MODEL_BASE_URL, error))?;
        self.cleanup_partial_downloads().await?;

        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(DOWNLOAD_TIMEOUT)
            .build()
            .map_err(|error| TranslationError::model_download_failed(MODEL_BASE_URL, error))?;

        for artifact in MODEL_ARTIFACTS {
            let path = self.artifact_path(*artifact);
            if artifact_is_verified(&path, *artifact) {
                continue;
            }

            if path.exists() {
                tokio::fs::remove_file(&path)
                    .await
                    .map_err(|error| TranslationError::model_download_failed(Self::artifact_url(*artifact), error))?;
            }

            self.download_artifact(&client, *artifact).await?;
        }

        match self.probe() {
            TranslationModelReadiness::Ready { path } => Ok(path),
            TranslationModelReadiness::Missing { path } => Err(TranslationError::ModelNotReady {
                path: path.display().to_string(),
            }),
            TranslationModelReadiness::Corrupted { path, reason } => Err(TranslationError::ModelIntegrityFailed {
                message: format!("{}: {reason}", path.display()),
            }),
        }
    }

    async fn download_artifact(&self, client: &reqwest::Client, artifact: ModelArtifact) -> Result<()> {
        let url = Self::artifact_url(artifact);
        let response = client
            .get(&url)
            .send()
            .await
            .map_err(|error| TranslationError::model_download_failed(&url, error))?
            .error_for_status()
            .map_err(|error| TranslationError::model_download_failed(&url, error))?;

        if let Some(content_length) = response.content_length()
            && content_length != artifact.size_bytes
        {
            return Err(TranslationError::ModelIntegrityFailed {
                message: format!(
                    "{} size mismatch before download: expected {} bytes, got {content_length}",
                    artifact.file_name, artifact.size_bytes
                ),
            });
        }

        let partial_path = self.partial_path(artifact);
        let mut file = tokio::fs::File::create(&partial_path)
            .await
            .map_err(|error| TranslationError::model_download_failed(&url, error))?;
        let mut stream = response.bytes_stream();
        let mut hasher = Sha256::new();
        let mut bytes_downloaded = 0_u64;
        let mut next_progress = PROGRESS_INTERVAL_BYTES;

        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|error| TranslationError::model_download_failed(&url, error))?;
            bytes_downloaded = bytes_downloaded.saturating_add(u64::try_from(chunk.len()).unwrap_or(u64::MAX));
            if bytes_downloaded > artifact.size_bytes {
                let _ = tokio::fs::remove_file(&partial_path).await;
                return Err(TranslationError::ModelIntegrityFailed {
                    message: format!("{} exceeded expected size after {bytes_downloaded} bytes", artifact.file_name),
                });
            }

            if bytes_downloaded >= next_progress || bytes_downloaded == artifact.size_bytes {
                tracing::info!(
                    artifact = artifact.file_name,
                    bytes_downloaded,
                    total_bytes = artifact.size_bytes,
                    "downloading translation model"
                );
                next_progress = next_progress.saturating_add(PROGRESS_INTERVAL_BYTES);
            }

            hasher.update(&chunk);
            file.write_all(&chunk)
                .await
                .map_err(|error| TranslationError::model_download_failed(&url, error))?;
        }

        if bytes_downloaded != artifact.size_bytes {
            let _ = tokio::fs::remove_file(&partial_path).await;
            return Err(TranslationError::ModelIntegrityFailed {
                message: format!(
                    "{} truncated: expected {} bytes, got {bytes_downloaded}",
                    artifact.file_name, artifact.size_bytes
                ),
            });
        }

        let actual_sha256 = sha256_hex(&hasher.finalize());
        if actual_sha256 != artifact.sha256 {
            let _ = tokio::fs::remove_file(&partial_path).await;
            return Err(TranslationError::ModelIntegrityFailed {
                message: format!(
                    "{} expected SHA-256 {}, got {actual_sha256}",
                    artifact.file_name, artifact.sha256
                ),
            });
        }

        file.flush()
            .await
            .map_err(|error| TranslationError::model_download_failed(&url, error))?;
        file.sync_all()
            .await
            .map_err(|error| TranslationError::model_download_failed(&url, error))?;
        drop(file);

        tokio::fs::rename(&partial_path, self.artifact_path(artifact))
            .await
            .map_err(|error| TranslationError::model_download_failed(&url, error))?;
        self.sync_model_directory(&url).await?;
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    async fn sync_model_directory(&self, url: &str) -> Result<()> {
        tokio::fs::File::open(&self.model_directory)
            .await
            .map_err(|error| TranslationError::model_download_failed(url, error))?
            .sync_all()
            .await
            .map_err(|error| TranslationError::model_download_failed(url, error))
    }

    #[cfg(target_os = "windows")]
    async fn sync_model_directory(&self, _url: &str) -> Result<()> {
        Ok(())
    }
}

fn artifact_is_verified(path: &Path, artifact: ModelArtifact) -> bool {
    path.metadata().is_ok_and(|metadata| metadata.len() == artifact.size_bytes)
        && verify_sha256(path, artifact.sha256).unwrap_or(false)
}

fn verify_sha256(path: &Path, expected: &str) -> std::io::Result<bool> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let bytes_read = file.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(buffer.get(..bytes_read).expect("bytes_read cannot exceed buffer length"));
    }

    Ok(sha256_hex(&hasher.finalize()) == expected)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut output, "{byte:02x}");
    }
    output
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn manager_fixture() -> TranslationModelManager {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after unix epoch")
            .as_nanos();
        let config = TranslationConfig {
            model_directory: std::env::temp_dir().join(format!("ptt-translation-model-{timestamp}")),
            ..TranslationConfig::default()
        };
        TranslationModelManager::new(&config)
    }

    #[test]
    fn probe_reports_first_missing_artifact() {
        let manager = manager_fixture();

        assert!(matches!(
            manager.probe(),
            TranslationModelReadiness::Missing { path }
                if path.ends_with("config.json")
        ));
    }

    #[test]
    fn probe_rejects_wrong_artifact_size() {
        let manager = manager_fixture();
        std::fs::create_dir_all(manager.model_directory()).expect("fixture directory should be created");
        std::fs::write(manager.model_directory().join("config.json"), b"bad")
            .expect("fixture artifact should be written");

        assert!(matches!(
            manager.probe(),
            TranslationModelReadiness::Corrupted { path, .. }
                if path.ends_with("config.json")
        ));
    }

    #[tokio::test]
    async fn cleanup_removes_every_partial_artifact() {
        let manager = manager_fixture();
        tokio::fs::create_dir_all(manager.model_directory())
            .await
            .expect("fixture directory should be created");
        for artifact in MODEL_ARTIFACTS {
            tokio::fs::write(manager.partial_path(*artifact), b"partial")
                .await
                .expect("partial artifact should be written");
        }

        manager
            .cleanup_partial_downloads()
            .await
            .expect("partial cleanup should succeed");

        assert!(MODEL_ARTIFACTS.iter().all(|artifact| !manager.partial_path(*artifact).exists()));
    }

    #[test]
    fn model_source_is_pinned_to_an_immutable_revision() {
        assert_eq!(TranslationModelManager::model_repository(), MODEL_REPOSITORY);
        assert_eq!(TranslationModelManager::model_revision().len(), 40);
        assert!(MODEL_ARTIFACTS.iter().all(|artifact| artifact.sha256.len() == 64));
    }
}
