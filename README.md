# ptt-transcriber

[![CI](https://github.com/v3rbalgit/ptt-transcriber/actions/workflows/ci.yml/badge.svg)](https://github.com/v3rbalgit/ptt-transcriber/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/v3rbalgit/ptt-transcriber?include_prereleases&sort=semver)](https://github.com/v3rbalgit/ptt-transcriber/releases)
[![License](https://img.shields.io/github/license/v3rbalgit/ptt-transcriber)](LICENSE)
![Platforms: Linux · macOS · Windows](https://img.shields.io/badge/platforms-Linux%20X11%20%C2%B7%20macOS%20%C2%B7%20Windows-blue)

A cross-platform push-to-talk transcription app. Hold a shortcut, speak, release -- your transcript or on-device translation appears wherever you're typing.

Transcription runs locally via [whisper.cpp](https://github.com/ggerganov/whisper.cpp), with GPU acceleration on supported hardware. Optional text translation runs locally through [CTranslate2](https://github.com/OpenNMT/CTranslate2) and the MIT-licensed [M2M100 418M](https://huggingface.co/facebook/m2m100_418M) model. No cloud services, no API keys, no dictated text leaves your machine.

<!-- TODO: add a short GIF or screenshot of the settings/tray once the first release is cut. -->

## What this is

- A local-first push-to-talk transcription utility: hold the shortcut, speak, release, get text.
- Optional transcript-first translation between the supported languages, with fixed or auto-detected source language.
- A tray app that stays out of your way until you need it.
- Cross-platform across Linux X11, macOS, and Windows.

## What this isn't

- A cloud transcription client (no API keys, no remote calls, no telemetry).
- A real-time streaming transcriber -- transcription happens on release, not as you speak.
- A dictation grammar system ("say comma", "new line", etc.).
- Wayland-compatible -- global hotkeys and synthetic input on Wayland don't have stable cross-compositor APIs today.

## Install

Pre-built Linux and Windows binaries require an x86-64 CPU with AVX2 (Intel Haswell / AMD Excavator, 2013+). Older CPUs need a [build from source](CONTRIBUTING.md). macOS binaries are Apple Silicon only.

### Linux (X11)

Download the `.AppImage` or `.deb` from the [latest release](https://github.com/v3rbalgit/ptt-transcriber/releases/latest).

- **AppImage**: `chmod +x ptt-transcriber_*.AppImage && ./ptt-transcriber_*.AppImage`.
- **Deb**: `sudo apt install ./ptt-transcriber_*_amd64.deb`.

### macOS

Download the `.dmg` from the [latest release](https://github.com/v3rbalgit/ptt-transcriber/releases/latest), open it, and drag the app to `/Applications`.

Because the binary is not yet code-signed, Gatekeeper will refuse to launch it on first run. Right-click the app in Finder, choose **Open**, then click **Open** in the dialog. You only need to do this once.

The app will also prompt for **Accessibility** permission the first time it needs to inject keystrokes -- grant it in System Settings -> Privacy & Security -> Accessibility.

### Windows

Download the `.msi` from the [latest release](https://github.com/v3rbalgit/ptt-transcriber/releases/latest) and run it.

Because the installer is not yet code-signed, SmartScreen will show a warning on first run. Click **More info** -> **Run anyway**.

### First launch

On first launch, ptt-transcriber downloads the Whisper model selected for your hardware (57 MB - 547 MB depending on available RAM, GPU, and source language). When translation is enabled, it also downloads one multilingual int8 translation model (about 496 MB). Subsequent launches use the verified local cache.

## Usage

1. The app lives in the system tray after launch.
2. Press and hold the configured hotkey (default: `Ctrl+Shift+Space`) in any app.
3. Speak.
4. Release the hotkey. The transcript (or configured translation, when enabled) is typed into the focused app, or copied to the clipboard if injection isn't available.

The tray menu provides status, settings, help/about, config folder access, and a quit action.

## Configuration

Settings are stored in a TOML file and can be edited through the tray menu (Settings) or by hand.

| Platform | Config path |
| ---------- | ------------- |
| Linux | `~/.config/ptt-transcriber/ptt-transcriber.toml` |
| macOS | `~/Library/Application Support/ptt-transcriber/ptt-transcriber.toml` |
| Windows | `%APPDATA%\ptt-transcriber\ptt-transcriber.toml` |

If the file doesn't exist, the app creates it with defaults on first run.

### Example config

```toml
[hotkey]
shortcut = "Ctrl+Shift+Space"

[transcription]
language = "auto"                 # source language code, or "auto"
model_auto_select = true
# model = "ggml-base.en-q5_1.bin"   # only used when model_auto_select = false

[transcription.gpu]
preference = "auto"          # "auto" or "cpu_only"

[transcription.translation]
enabled = true
target_language = "en"       # en, cs, sk, de, es, fr, it, or pt

[output]
mode = "inject"              # "inject" or "clipboard_only"

[logging]
mode = "console"             # "console", "dual" (console + file), or "off"
level = "info"
```

### Settings reference

#### Hotkey

The global push-to-talk shortcut. Default: `Ctrl+Shift+Space`. Supports modifier keys (`Ctrl`, `Alt`, `Shift`, `Super`) combined with a single key. Can be captured interactively in the settings window.

#### Transcription

**Source language** -- ISO 639-1 code (`en`, `de`, `cs`, `sk`, `es`, `fr`, `it`, `pt`) or `auto` for auto-detection. English-only Whisper models are selected when the language is explicitly set to English; multilingual models are used otherwise.

**Translation** -- When enabled, Whisper still transcribes in the source language. The app then passes that exact transcript and its detected language to a separate M2M100 text translator before delivery. Targets are `en`, `cs`, `sk`, `de`, `es`, `fr`, `it`, and `pt`. This remains fully local and requires no API key. Translation does not restrict the Whisper model, so auto-selection can still use Large v3 Turbo for the best source transcript on capable hardware.

The translation bundle is an int8 CTranslate2 conversion of Meta's MIT-licensed M2M100 418M checkpoint. Downloads use an immutable model revision and verify the exact size and SHA-256 of all four artifacts before loading. The configured cache path is `transcription.translation.model_directory`; it defaults to an `m2m100-418m-ct2-int8` subdirectory inside the app's model directory.

**Model auto-select** -- When enabled (default), the app picks a Whisper model based on available RAM and GPU:

| Conditions | Model | Size |
| ------------ | ------- | ------ |
| 16+ GB RAM, GPU | Large v3 Turbo | ~547 MB |
| 8+ GB RAM, GPU, English | Medium English | ~514 MB |
| 8+ GB RAM, GPU, multilingual | Medium | ~514 MB |
| 4+ GB RAM, English | Small English | ~181 MB |
| 4+ GB RAM, multilingual | Small | ~181 MB |
| Low-memory English fallback | Base English | ~57 MB |
| Low-memory multilingual fallback | Base multilingual | ~57 MB |

When auto-select is off, you choose a model preset manually.

**GPU preference** -- `auto` uses GPU acceleration when the build includes a GPU backend. `cpu_only` forces CPU regardless of what's available.

#### Output

- **inject** (default) -- Types the transcript into the active application via the platform text injection API. Falls back to the clipboard if injection fails.
- **clipboard_only** -- Copies the transcript to the clipboard without attempting injection.

#### Logging

- **console** (default) -- Logs to stderr.
- **dual** -- Logs to both stderr and a rotating log file.
- **off** -- Disables logging.

Log files are written to:

| Platform | Log directory |
| ---------- | --------------- |
| Linux | `~/.local/state/ptt-transcriber/logs/` |
| macOS | `~/Library/Logs/ptt-transcriber/` |
| Windows | `%LOCALAPPDATA%\ptt-transcriber\logs\` |

## GPU support

Release installers ship with the GPU backend that makes sense per platform:

- **macOS** -- Metal.
- **Linux / Windows** -- Vulkan. Works on AMD, Intel, and NVIDIA with recent drivers; falls back to CPU if no Vulkan device is present at runtime.

CUDA is available as a Cargo feature but not shipped in release artifacts -- NVIDIA users with CUDA-specific needs can build from source.

## Building from source

Prerequisites:

- [Rust 1.94+](https://rustup.rs/) (pinned in `rust-toolchain.toml`; required by the 2024 edition)
- [CMake](https://cmake.org/) (required by whisper.cpp, CTranslate2, and SentencePiece)
- **Linux:** X11 development headers, GTK3, WebKitGTK 4.1, ALSA dev headers. For Vulkan: `libvulkan-dev`.
- **macOS:** Xcode command-line tools (`xcode-select --install`)
- **Windows:** MSVC build tools. The repository configures the static MSVC runtime required by CTranslate2. For Vulkan: [Vulkan SDK from LunarG](https://vulkan.lunarg.com/sdk/home).

Run from source:

```sh
# CPU-only (all platforms)
cargo run -p ptt-transcriber

# GPU acceleration
cargo run -p ptt-transcriber --features gpu-metal                                            # macOS
GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF cargo run -p ptt-transcriber --features gpu-vulkan    # Linux/Windows
CMAKE_CUDA_ARCHITECTURES=86-real cargo run -p ptt-transcriber --features gpu-cuda            # Linux/Windows, NVIDIA
```

## Project structure

```
apps/ptt-transcriber    Tauri app: tray shell, daemon loop, orchestrator, settings UI
crates/ptt-config       Config schema, TOML loading/saving, validation, defaults
crates/ptt-core         Push-to-talk state machine
crates/ptt-audio        Recording session boundary, audio normalization, CPAL recorder
crates/ptt-transcription  Whisper backend, model download/caching, GPU capability reporting
crates/ptt-translation  M2M100/CTranslate2 backend and verified model bundle management
crates/ptt-output       Text injection (enigo) and clipboard (arboard) adapters
```

Architecture and testing strategy live in [`docs/`](docs/). Maintainer release procedure lives in [`docs/releasing.md`](docs/releasing.md).

## Development

```sh
# One-time: install the pre-commit hook (runs fmt + clippy on staged .rs files)
just install-hooks

# Full quality gate (format, lint, test, build)
just quality

# Run tests
just test

# Smoke-test local text translation (downloads the model on first use)
cargo run -p ptt-translation --example translate -- sk en "Ahoj, ako sa máš?"

# GPU validation on Linux
just quality-gpu-linux
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for how to file bugs, propose features, and submit pull requests. See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) for community expectations. Security issues follow the process in [SECURITY.md](SECURITY.md).

## Changelog

Notable changes per release live in [CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE)
