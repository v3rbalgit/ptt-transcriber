//! OS shell actions triggered from the tray menu.
//!
//! The launcher is injected as a closure so the "open folder" behavior
//! can be tested without spawning real processes.

use std::path::PathBuf;
use std::process::Command;

use ptt_config::default_config_path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ShellActionError {
    #[error("failed to create config directory at {path}: {source}")]
    CreateConfigDirectory {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to open config directory with {program}: {source}")]
    OpenConfigDirectory {
        program: &'static str,
        #[source]
        source: std::io::Error,
    },
}

pub fn config_directory_path() -> PathBuf {
    default_config_path()
        .parent()
        .expect("default config path always has a parent directory")
        .to_path_buf()
}

pub fn open_config_directory() -> Result<(), ShellActionError> {
    open_config_directory_with(|program, path| Command::new(program).arg(path).spawn().map(|_| ()))
}

fn open_config_directory_with<F>(launcher: F) -> Result<(), ShellActionError>
where
    F: FnOnce(&'static str, &PathBuf) -> std::io::Result<()>,
{
    let directory = config_directory_path();
    std::fs::create_dir_all(&directory).map_err(|source| ShellActionError::CreateConfigDirectory {
        path: directory.clone(),
        source,
    })?;

    let opener = opener_program();
    launcher(opener, &directory).map_err(|source| ShellActionError::OpenConfigDirectory {
        program: opener,
        source,
    })
}

#[cfg(target_os = "windows")]
const fn opener_program() -> &'static str {
    "explorer"
}

#[cfg(target_os = "macos")]
const fn opener_program() -> &'static str {
    "open"
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
const fn opener_program() -> &'static str {
    "xdg-open"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    #[test]
    fn config_directory_matches_default_config_parent() {
        let expected = default_config_path()
            .parent()
            .expect("default config path should have a parent")
            .to_path_buf();

        assert_eq!(config_directory_path(), expected);
    }

    #[test]
    fn open_config_directory_uses_expected_path_and_launcher() {
        let captured = Arc::new(Mutex::new(None::<(String, PathBuf)>));
        let captured_clone = Arc::clone(&captured);

        open_config_directory_with(|program, path| {
            *captured_clone.lock().expect("capture mutex should not be poisoned") =
                Some((program.to_owned(), path.clone()));
            Ok(())
        })
        .expect("open config helper should succeed through fake launcher");

        let (program, path) = captured
            .lock()
            .expect("capture mutex should not be poisoned")
            .clone()
            .expect("launcher should have been called");

        assert_eq!(program, opener_program());
        assert_eq!(path, config_directory_path());
        assert!(Path::new(&path).is_dir());
    }
}
