# Launch Plan: v0.1.0 Public Release

Plan for turning ptt-transcriber into a proper open-source project. This is the persistent checklist we work from across sessions -- tick items as they land, note decisions and why in place.

## Goals

- Ship a clean v0.1.0 public release that installs and runs on Linux, macOS, and Windows without the maintainer having to hand-hold anyone through it.
- Establish conventions up front (versioning, changelog, release flow) so we don't improvise later.
- Stay inside solo-maintainer capacity -- no gold-plating, no commitments the one maintainer can't keep.

## Constraints and context

- Single maintainer (Boris). First open-source project.
- Repository is currently private. Public flip happens at the end, not the start.
- Workspace already has `MIT LICENSE`. Starting version is `0.1.0` in `Cargo.toml`.
- Tauri bundler is already configured; whisper models download on first run, not bundled.

## Sequence

### 1. CI build, test, lint

**Why first:** catches regressions on every push, and the matrix build surfaces platform-specific breakage while the repo is still private and the consequences are low.

- [x] `.github/workflows/ci.yml` -- on push to `main` and on PRs: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test --workspace`
- [x] Matrix: ubuntu-latest, macos-latest, windows-latest
- [x] Pin toolchain via `rust-toolchain.toml` (already present)
- [x] Verify green on a test push before moving on

### 2. Release pipeline

**Why next:** forces us to actually produce installers for each OS and catch packaging problems while there are no users yet.

- [x] `.github/workflows/release.yml` using `tauri-apps/tauri-action`
- [x] Trigger: pushing a git tag of shape `v*.*.*` (+ `workflow_dispatch` for manual rebuilds of an existing tag)
- [x] Matrix: ubuntu-latest (`.deb`, `.AppImage`), macos-latest (`.dmg`), windows-latest (`.msi`, `.exe`)
- [x] GPU backend selection for release artifacts: CPU + Vulkan on Linux/Windows, Metal on macOS. CUDA stays as an opt-in feature flag for build-from-source, not a release artifact.
- [x] Workflow creates a GitHub Release (draft), uploads installers as assets
- [x] Manual review before publishing the draft release
- [x] Belt-and-braces: pre-build `verify-tag` job fails if the tag doesn't descend from `main` or doesn't match `Cargo.toml` workspace version
- [x] `cargo-release` + `release.toml` drive version bump + CHANGELOG rewrite + tag creation from a single command (see `docs/releasing.md`)
- [x] `CHANGELOG.md` scaffolded (pulled forward from step 4.1) -- `cargo-release` rewrites it on each release
- [x] Multi-resolution `icons/icon.icns` generated for macOS bundling

### 3. First private release (v0.1.0)

**Why before going public:** prove the whole pipeline end-to-end, install the installers on actual machines, fix whatever the automation missed.

- [ ] Update `CHANGELOG.md` for v0.1.0 (see step 4.1)
- [ ] `git tag -a v0.1.0 -m "v0.1.0"` and push
- [ ] Watch the release workflow complete; download all three installers
- [ ] Install on: Linux (personal machine), macOS (M4), Windows (whatever's available)
- [ ] Smoke test on each: hotkey works, transcription runs, output mode toggle live-applies, restart prompt works
- [ ] Fix anything that breaks; re-tag if needed (delete the bad tag first, create `v0.1.0` fresh)
- [ ] Publish the GitHub Release draft once everything's clean

### 4. Repo hygiene files

**Why:** signals to visitors that the project is maintained and tells them how to interact with it.

- [x] `CHANGELOG.md` -- Keep a Changelog format. One `## [Unreleased]` section above the latest release. Forces us to think about what users see. *(pulled forward into step 2)*
- [ ] `CONTRIBUTING.md` -- short. How to build, what kinds of PRs I'll consider, "open an issue before a big PR". Link to `.github/` templates.
- [ ] `SECURITY.md` -- where to report vulnerabilities (private GitHub security advisories + maintainer email).
- [ ] `CODE_OF_CONDUCT.md` -- Contributor Covenant v2.1 boilerplate.
- [ ] `.github/ISSUE_TEMPLATE/bug_report.yml`
- [ ] `.github/ISSUE_TEMPLATE/feature_request.yml`
- [ ] `.github/PULL_REQUEST_TEMPLATE.md`

### 5. README polish

**Why:** first impression. If someone lands on the repo page and can't immediately tell what this does, how to install, and whether it's maintained, they leave.

- [ ] Screenshot or GIF of the settings window / tray
- [ ] Badges: build status, latest release, license, platforms
- [ ] "What this is / is not" so scope is clear (not a cloud transcription service, not real-time streaming, etc.)
- [ ] Install instructions per OS, including "first-run unsigned binary" workaround until signing lands (Gatekeeper on Mac, SmartScreen on Windows)
- [ ] Getting started: first hotkey press, model download expectations
- [ ] Link to `CONTRIBUTING.md`, `SECURITY.md`

### 6. Flip public

**Why:** all the preceding work means the repo is ready to be seen.

- [ ] Re-read README, CHANGELOG, ISSUE templates one more time as a stranger would
- [ ] GitHub repo settings: make public
- [ ] Add GitHub topics: `tauri`, `rust`, `whisper`, `speech-to-text`, `dictation`, `push-to-talk`, `linux`, `macos`, `windows`, `local-first`
- [ ] Set repo description (one short sentence)
- [ ] Enable GitHub Discussions (optional; can be a lighter alternative to issues for questions)
- [ ] Pin a `## Scope and status` issue explaining project goals + non-goals, and a one-sentence maintainer availability note

### 7. After launch (ongoing)

**Why:** expectations management is what separates a sustainable OSS project from a burned-out one.

- Respond-quickly trumps resolve-quickly. A "thanks, logged, I'll triage this week" beats silence.
- Don't accept PRs you don't fully understand.
- Keep `CHANGELOG.md` fresh as work lands.
- Cut releases on a cadence you can sustain -- every few weeks is plenty; nobody needs a nightly build.
- When a breaking change lands and a 1.0 hasn't happened yet, bump the minor in 0.x. When you commit to API stability, bump to 1.0.

## Decisions locked in (as of 2026-04-18)

- **License**: MIT (already in the repo).
- **Starting version**: 0.1.0. Stay in 0.x until the public surface stabilizes.
- **Tagging**: `vX.Y.Z` annotated tags.
- **Commit convention**: conventional commits (`feat:`, `fix:`, `chore:`, `docs:`, `refactor:`, `test:`).
- **Code signing**: deferred. Ship unsigned for v0.1.0 with platform workarounds documented. Revisit if/when unsigned friction loses adopters.
- **Auto-updater**: deferred. Users grab new versions from GitHub Releases.
- **Release artifacts**: CPU + Vulkan build for Linux/Windows, Metal for macOS. CUDA stays as a Cargo feature for people who want to build from source.

## Open questions

- GitHub Discussions on or off at launch? (Leaning on.)
- Do we publish any of the workspace crates to crates.io, or only distribute the app via GitHub Releases?  (Probably only the app; the library crates aren't meant as reusable deps yet.)
- When/if a first contributor shows up, do we require DCO / CLA? (Leaning: neither. Too heavy for this project's scale.)

## References

- Tauri action: <https://github.com/tauri-apps/tauri-action>
- Keep a Changelog: <https://keepachangelog.com/en/1.1.0/>
- Semver: <https://semver.org/>
- Contributor Covenant: <https://www.contributor-covenant.org/>
- GitHub security advisories: <https://docs.github.com/en/code-security/security-advisories>
