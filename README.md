# ptt-transcriber

A cross-platform push-to-talk transcription app. Hold a shortcut, speak, release -- your words appear wherever you're typing.

Transcription runs locally via [whisper.cpp](https://github.com/ggerganov/whisper.cpp), with GPU acceleration on supported hardware. No cloud services, no API keys, no data leaves your machine.

## How it works

1. A background daemon listens for the configured global hotkey.
2. While the key is held, audio is captured from your default microphone.
3. On release, the audio is transcribed locally with Whisper.
4. The transcript is injected into the active application, or copied to the clipboard as a fallback.

The app lives in the system tray. Status changes (ready, recording, transcribing, error) are reflected in the tray icon and menu.

## Platforms

| Platform | Status | GPU backend |
|----------|--------|-------------|
| Linux X11 | Validated | CUDA, Vulkan |
| macOS | Validated (Apple Silicon M4) | Metal |
| Windows | Builds, untested | CUDA, Vulkan |

Wayland is not supported (global hotkeys and synthetic input lack stable APIs).

## Getting started

### Prerequisites

- [Rust 1.94+](https://rustup.rs/) (pinned in `rust-toolchain.toml`; required by the 2024 edition)
- [CMake](https://cmake.org/) (required by whisper.cpp)
- **Linux:** X11 development headers, GTK3, WebKitGTK
- **macOS:** Xcode command-line tools (`xcode-select --install`)
- **Windows:** MSVC build tools

Linux X11 output injection uses `enigo`'s `xdo` backend. Install `libxdo-dev` before building or testing on Debian/Ubuntu/Linux Mint:

- `sudo apt install libxdo-dev`

### Build and run

**CPU-only (all platforms):**

```sh
cargo run -p ptt-transcriber
```

**With GPU acceleration:**

```sh
# macOS (Metal)
cargo run -p ptt-transcriber --features gpu-metal

# Linux / Windows (CUDA)
CMAKE_CUDA_ARCHITECTURES=86-real cargo run -p ptt-transcriber --features gpu-cuda

# Linux / Windows (Vulkan)
GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF cargo run -p ptt-transcriber --features gpu-vulkan
```

On first launch, the configured Whisper model is downloaded automatically to the local cache.

## Configuration

Settings are stored in a TOML file and can be edited through the tray menu (Settings) or by hand:

| Platform | Config path |
|----------|-------------|
| Linux | `~/.config/ptt-transcriber/ptt-transcriber.toml` |
| macOS | `~/Library/Application Support/ptt-transcriber/ptt-transcriber.toml` |
| Windows | `%APPDATA%\ptt-transcriber\ptt-transcriber.toml` |

If the file doesn't exist, the app creates it with defaults on first run.

### Example config

```toml
[hotkey]
shortcut = "Ctrl+Shift+Space"

[transcription]
language = "en"
model_auto_select = true
# model = "ggml-base.en-q5_1.bin"   # only used when model_auto_select = false

[transcription.gpu]
preference = "auto"          # "auto" or "cpu_only"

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

**Language** -- ISO 639-1 code (`en`, `de`, `cs`, `sk`, `es`, `fr`, `it`, `pt`) or `auto` for auto-detection. English-only models are selected when the language is explicitly set to English; multilingual models are used otherwise.

**Model auto-select** -- When enabled (default), the app picks a Whisper model based on available RAM and GPU:

| Conditions | Model | Size |
|------------|-------|------|
| 16+ GB RAM, GPU | Large v3 Turbo | ~547 MB |
| 8+ GB RAM, GPU, English | Medium English | ~514 MB |
| 8+ GB RAM, GPU, multilingual | Medium | ~514 MB |
| 4+ GB RAM, English | Small English | ~181 MB |
| 4+ GB RAM, multilingual | Small | ~181 MB |
| Fallback | Base English | ~96 MB |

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
|----------|---------------|
| Linux | `~/.local/state/ptt-transcriber/logs/` |
| macOS | `~/Library/Logs/ptt-transcriber/` |
| Windows | `%LOCALAPPDATA%\ptt-transcriber\logs\` |

## System tray

The app runs as a tray application with no persistent window. The tray menu provides:

- **Status** -- Current state (waiting, recording, transcribing, error)
- **Settings** -- Opens the settings window
- **Help / About** -- Shows version, configured hotkey, and engine info
- **Open Config Folder** -- Opens the config directory in the file manager
- **Quit** -- Shuts down cleanly

Tray icons change dynamically to reflect the current state.

## Project structure

```
apps/ptt-transcriber    Tauri app: tray shell, daemon loop, orchestrator, settings UI
crates/ptt-config       Config schema, TOML loading/saving, validation, defaults
crates/ptt-core         Push-to-talk state machine
crates/ptt-audio        Recording session boundary, audio normalization, CPAL recorder
crates/ptt-transcription  Whisper backend, model download/caching, GPU capability reporting
crates/ptt-output       Text injection (enigo) and clipboard (arboard) adapters
```

## Development

```sh
# Full quality gate (format, lint, test, build)
just quality

# Run tests
just test

# GPU validation on Linux
just quality-gpu-linux
```

See [`docs/`](docs/) for architecture, implementation plan, and testing strategy.

## License

[MIT](LICENSE)
