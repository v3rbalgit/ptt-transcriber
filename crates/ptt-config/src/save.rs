use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::AppConfig;
use crate::defaults::default_config_path;
use crate::error::ConfigSaveError;

/// Saves configuration to an explicit TOML file path.
pub fn save_to_path(path: impl AsRef<Path>, config: &AppConfig) -> Result<(), ConfigSaveError> {
    config.validate()?;

    let path = path.as_ref();
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| ConfigSaveError::CreateDirectory {
        path: parent.to_path_buf(),
        source,
    })?;

    let toml = toml::to_string_pretty(config)?;
    let tmp_path = temp_path_for(path);

    {
        let mut file = fs::File::create(&tmp_path).map_err(|source| ConfigSaveError::Write {
            path: tmp_path.clone(),
            source,
        })?;
        file.write_all(toml.as_bytes()).map_err(|source| ConfigSaveError::Write {
            path: tmp_path.clone(),
            source,
        })?;
        file.sync_all().map_err(|source| ConfigSaveError::SyncFile {
            path: tmp_path.clone(),
            source,
        })?;
    }

    fs::rename(&tmp_path, path).map_err(|source| ConfigSaveError::Rename {
        from: tmp_path.clone(),
        to: path.to_path_buf(),
        source,
    })?;

    open_directory_for_sync(parent)
        .and_then(|file| file.sync_all())
        .map_err(|source| ConfigSaveError::SyncDirectory {
            path: parent.to_path_buf(),
            source,
        })?;

    Ok(())
}

/// Opens a directory handle suitable for `sync_all` / FlushFileBuffers.
///
/// Windows' `CreateFileW` refuses to open a directory without the
/// `FILE_FLAG_BACKUP_SEMANTICS` flag, which Rust's default `File::open`
/// doesn't set -- hence the platform-specific split. Without this helper
/// the naive open would fail with `PermissionDenied` on Windows, leaving
/// the rename unflushed at the filesystem-metadata level.
fn open_directory_for_sync(path: &Path) -> std::io::Result<fs::File> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // winapi constant; avoid a windows-sys dep just for one flag value.
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        fs::OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
    }
    #[cfg(not(target_os = "windows"))]
    {
        fs::File::open(path)
    }
}

/// Saves configuration to the platform default config path.
pub fn save_to_default(config: &AppConfig) -> Result<PathBuf, ConfigSaveError> {
    let path = default_config_path();
    save_to_path(&path, config)?;
    Ok(path)
}

fn temp_path_for(path: &Path) -> PathBuf {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("ptt-transcriber.toml");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after unix epoch")
        .as_nanos();
    path.parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!(".{file_name}.{stamp}.tmp"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AppConfig, HotkeyConfig, OutputConfig, OutputMode};
    use crate::load::load_from_path;

    #[test]
    fn save_to_path_creates_parent_directory() {
        let path = unique_test_path("save-creates-parent").join("nested").join("config.toml");
        let config = AppConfig::default();

        save_to_path(&path, &config).expect("save should create parent dirs");

        assert!(path.exists());
        let _ = fs::remove_dir_all(path.parent().and_then(Path::parent).expect("test path should be nested"));
    }

    #[test]
    fn save_to_path_round_trips_with_loader() {
        let path = unique_test_path("save-roundtrip").join("config.toml");
        let config = AppConfig {
            hotkey: HotkeyConfig {
                shortcut: "F10".to_owned(),
            },
            output: OutputConfig {
                mode: OutputMode::ClipboardOnly,
            },
            ..AppConfig::default()
        };

        save_to_path(&path, &config).expect("save should succeed");
        let loaded = load_from_path(&path).expect("saved config should load back");

        assert_eq!(loaded, config);
        let _ = fs::remove_dir_all(path.parent().expect("test file should have parent"));
    }

    #[test]
    fn save_to_path_rejects_invalid_config() {
        let path = unique_test_path("save-invalid").join("config.toml");
        let invalid = AppConfig {
            hotkey: HotkeyConfig {
                shortcut: "   ".to_owned(),
            },
            ..AppConfig::default()
        };

        let error = save_to_path(&path, &invalid).expect_err("invalid config should not be written");
        assert!(matches!(error, ConfigSaveError::Validation(_)));
        assert!(!path.exists());
    }

    #[test]
    fn save_to_path_does_not_leave_temp_files_behind() {
        let dir = unique_test_path("save-temp-cleanup");
        let path = dir.join("config.toml");

        save_to_path(&path, &AppConfig::default()).expect("save should succeed");

        let leftovers = fs::read_dir(&dir)
            .expect("test dir should exist")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp"))
            .count();

        assert_eq!(leftovers, 0);
        let _ = fs::remove_dir_all(dir);
    }

    fn unique_test_path(prefix: &str) -> PathBuf {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after unix epoch")
            .as_nanos();

        std::env::temp_dir().join(format!("ptt-config-{prefix}-{timestamp}"))
    }
}
