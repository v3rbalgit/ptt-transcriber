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
