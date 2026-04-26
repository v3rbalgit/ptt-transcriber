set shell := ["bash", "-euo", "pipefail", "-c"]

default:
    @just --list

# Points git at the repo's tracked hooks directory so `pre-commit` runs
# `just fmt` + `just lint` on staged Rust files. One-time per clone.
install-hooks:
    git config core.hooksPath .githooks
    @echo "git hooks installed (core.hooksPath -> .githooks)"

check:
    cargo check --workspace

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

lint:
    cargo clippy --workspace --all-targets -- -D warnings

test:
    cargo test --workspace

build:
    cargo build --workspace

# Local-test runs. Each recipe forwards extra args (e.g. `just run --release`)
# to cargo. CPU is the default everywhere; the GPU variants only build on the
# matching platform. The CUDA recipe hardcodes the maintainer's RTX 3080 Ti
# compute capability (sm_86) -- adjust CMAKE_CUDA_ARCHITECTURES if you target
# a different generation.

run *args:
    cargo run -p ptt-transcriber {{args}}

run-vulkan *args:
    GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF cargo run -p ptt-transcriber --features gpu-vulkan {{args}}

run-metal *args:
    cargo run -p ptt-transcriber --features gpu-metal {{args}}

run-cuda *args:
    CMAKE_CUDA_ARCHITECTURES=86-real cargo run -p ptt-transcriber --features gpu-cuda {{args}}

# Watch-and-rerun development loop. Rebuilds and relaunches the app on every
# source change. Requires `cargo install cargo-watch`. The `-c` flag clears
# the terminal between runs so each rebuild starts on a fresh screen. Mirrors
# the `run-*` recipes for backend selection.

dev *args:
    cargo watch -c -x 'run -p ptt-transcriber {{args}}'

dev-vulkan *args:
    GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF cargo watch -c -x 'run -p ptt-transcriber --features gpu-vulkan {{args}}'

dev-metal *args:
    cargo watch -c -x 'run -p ptt-transcriber --features gpu-metal {{args}}'

dev-cuda *args:
    CMAKE_CUDA_ARCHITECTURES=86-real cargo watch -c -x 'run -p ptt-transcriber --features gpu-cuda {{args}}'

quality:
    just fmt-check
    just lint
    just test
    just build

test-transcription-no-default:
    cargo test -p ptt-transcription --no-default-features

gpu-vulkan-test:
    GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF cargo test -p ptt-transcription --features gpu-vulkan

gpu-vulkan-lint:
    GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF cargo clippy -p ptt-transcription --tests --features gpu-vulkan -- -D warnings

gpu-vulkan-build:
    GGML_VULKAN_COOPMAT2_GLSLC_SUPPORT=OFF cargo build -p ptt-transcriber --features gpu-vulkan

gpu-cuda-test:
    CMAKE_CUDA_ARCHITECTURES=86-real cargo test -p ptt-transcription --features gpu-cuda

gpu-cuda-lint:
    CMAKE_CUDA_ARCHITECTURES=86-real cargo clippy -p ptt-transcription --tests --features gpu-cuda -- -D warnings

gpu-cuda-build:
    CMAKE_CUDA_ARCHITECTURES=86-real cargo build -p ptt-transcriber --features gpu-cuda

quality-gpu-linux:
    just test-transcription-no-default
    just gpu-vulkan-test
    just gpu-vulkan-lint
    just gpu-vulkan-build
    just gpu-cuda-test
    just gpu-cuda-lint
    just gpu-cuda-build

clean:
    cargo clean
