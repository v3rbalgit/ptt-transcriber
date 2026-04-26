# Contributing to ptt-transcriber

Thanks for thinking about contributing. This is a solo-maintainer project, so please read this through before sinking time into a large patch.

## Before filing anything

- **Bugs**: open an issue with the bug-report template. Include your OS, the app version, how you installed it (GitHub Release or from source), and the steps to reproduce. If relevant, paste the last few lines of `ptt-transcriber`'s log -- see the [README](README.md#logging) for where those live.
- **Feature requests**: open an issue with the feature-request template *before* writing code. If the feature is out of scope, it's cheaper for both of us to know that up front. See "Scope" below for the rough fit test.
- **Questions or usage help**: GitHub Discussions is a better fit than Issues.

## Scope

ptt-transcriber aims to stay small and focused. It is:

- A local-first push-to-talk transcription utility.
- Cross-platform across Linux X11, macOS, and Windows.
- A tray app, not a document editor, and not a real-time streaming transcriber.

It is **not**:

- A cloud transcription client (no API keys, no remote calls).
- A dictation grammar or "press F9 to say comma" system.
- A Wayland-compatible app (global hotkeys and synthetic input on Wayland don't have stable APIs today).
- A large AI-assistant product. Transcription in, text out.

PRs that extend the app in ways consistent with that scope are welcome. PRs that broaden the product scope are unlikely to land without a prior issue discussion.

## Building from source

Prerequisites are listed in the [README](README.md#building-from-source). Once they're installed:

```sh
# One-time: install the pre-commit hook (runs fmt + clippy on staged .rs files)
just install-hooks

# Run the full quality gate the way CI does
just quality

# Run the app locally (CPU is the default; pick a backend recipe for GPU)
just run                     # CPU
just run-vulkan              # Vulkan (Linux/Windows)
just run-metal               # Metal (macOS)
just run-cuda                # CUDA (Linux/Windows, NVIDIA, hard-coded sm_86)
```

For a watch-and-rerun loop while iterating, install [`cargo-watch`](https://github.com/watchexec/cargo-watch) (`cargo install cargo-watch`) and use `just dev`, `just dev-vulkan`, `just dev-metal`, or `just dev-cuda`. Each rebuilds and relaunches on source changes.

The `justfile` has per-backend `gpu-*-test`, `gpu-*-lint`, and `gpu-*-build` recipes for non-default GPU validation outside the main `just quality` flow.

## Quality bar

CI runs format check, `cargo clippy --workspace --all-targets -- -D warnings`, the full test suite, and a release build across Linux, macOS, and Windows. All of these must pass. The pre-commit hook runs the first two on every commit so you get feedback fast.

Conventions for new code:

- **Conventional commits**: `feat:`, `fix:`, `chore:`, `docs:`, `refactor:`, `test:`. Bullet-list the changes in the body when there are several.
- **No `unwrap`/`panic!`/`todo!`/`unimplemented!`** in non-test code -- the workspace clippy config makes these hard denials.
- **Comment WHY, not WHAT**: well-named identifiers carry the "what." Comments are for non-obvious invariants, workarounds for specific bugs, and architectural relationships.
- **Platform-gated code**: CI runs clippy per-OS so `#[cfg(target_os = ...)]` blocks are linted on their native target. Don't assume a Linux-only quality pass clears Windows.

## Pull request flow

1. Open an issue first for anything larger than a small fix, so we can agree on the shape.
2. Fork, branch off `main`, make focused commits.
3. Run `just quality` locally before pushing.
4. Open the PR using the template. Describe what and why, not a diff summary.
5. CI runs; address any failures.
6. I'll review as I can. This is a part-time project; please don't expect same-day turnaround.

## Code of conduct

By participating you agree to abide by the [Code of Conduct](CODE_OF_CONDUCT.md). Be kind; be patient; assume good faith.

## Reporting security issues

Please do not open a public issue for vulnerabilities. See [SECURITY.md](SECURITY.md) for the private disclosure process.
