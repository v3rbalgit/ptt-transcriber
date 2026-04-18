# Releasing ptt-transcriber

This is the end-to-end release procedure for the maintainer. The goal is a reproducible, low-ceremony process that a first-time reader can follow without accidentally shipping something broken. It uses `cargo-release` (established Rust OSS tooling) so version bumps, tags, and CHANGELOG updates happen in a single command.

## Mental model

1. You run `cargo release <level>` locally.
2. `cargo-release` bumps the workspace version, rewrites `CHANGELOG.md`, commits, creates an annotated `v{version}` tag, and pushes.
3. The tag push triggers `.github/workflows/release.yml`.
4. CI verifies the tag descends from `main` and matches `Cargo.toml`, then builds installers for Linux / macOS / Windows and uploads them to a **draft** GitHub Release.
5. You review the draft release in the browser, smoke-test the installers, then hit "Publish".

The version in `Cargo.toml` (`[workspace.package].version`) is the single source of truth. The git tag and the release artifact names are derived from it; they can never drift out of sync because the workflow fails if they do.

## First-time setup

Install `cargo-release` once per machine:

```sh
cargo install cargo-release --locked
```

The workspace configuration in `release.toml` is already committed -- you don't configure anything per-machine beyond the binary itself.

## Pre-release checklist

Before cutting a release, verify:

- [ ] Working tree is clean (`git status` shows nothing to commit).
- [ ] You are on the `main` branch and up to date (`git switch main && git pull --ff-only`).
- [ ] CI is green on the latest `main` commit.
- [ ] `CHANGELOG.md` has meaningful content under `## [Unreleased]`. `cargo-release` will move that content into a dated release section and fail loudly if it can't find the header, but it won't check that the section is non-empty -- an empty release is your responsibility to avoid.
- [ ] You've decided the version bump level (see below).

## Picking the version bump

`ptt-transcriber` follows [Semantic Versioning](https://semver.org/). While the project is in `0.x`:

- **`patch`** (`0.1.0` -> `0.1.1`): bug fixes, documentation, no user-visible change of behavior.
- **`minor`** (`0.1.0` -> `0.2.0`): new features, non-breaking changes. Also used for breaking changes while in `0.x` -- the `0.y` number carries the "API generation" meaning until `1.0`.
- **`major`** (`0.1.0` -> `1.0.0`): first stable commitment. Only use this when you're explicitly promising API stability going forward.

For everyday releases pre-1.0, **`minor`** is the common choice.

## Cutting the release

Dry run first -- `cargo-release` prints what it would do without changing anything:

```sh
cargo release minor
```

If the dry-run output looks right, execute for real with `--execute`:

```sh
cargo release minor --execute
```

What happens, in order:

1. `cargo-release` reads `release.toml` and `Cargo.toml`.
2. Workspace version bumps from e.g. `0.1.0` to `0.2.0` in the root `Cargo.toml`.
3. `CHANGELOG.md` gets rewritten: `## [Unreleased]` -> `## [Unreleased]\n\n## [0.2.0] - YYYY-MM-DD`, and the link footers at the bottom get updated.
4. `cargo build` and `cargo test` run (because `verify = true` in `release.toml`). Failure aborts the release with no commits or tags created.
5. A commit is made: `chore: release 0.2.0` containing the `Cargo.toml` and `CHANGELOG.md` changes.
6. An annotated tag `v0.2.0` is created pointing at that commit.
7. Commit and tag are pushed to `origin/main`.
8. GitHub Actions picks up the tag push and starts the release workflow.

If anything goes wrong *after* the push, deal with it the way you would with any bad commit on `main` -- ideally a follow-up commit, not a force-push.

## What the release workflow does

Triggered by the tag push, `.github/workflows/release.yml` runs two jobs:

1. **verify-tag** (ubuntu, fast):
   - Confirms the tag commit descends from `origin/main`. A tag from a feature branch fails here.
   - Confirms the tag (e.g. `v0.2.0`) matches the workspace version in `Cargo.toml` (`0.2.0`). If you bumped manually and got them out of sync, this job catches it.
2. **build** (matrix: ubuntu-latest, macos-latest, windows-latest):
   - Installs platform build dependencies (GTK/WebKit on Linux, Vulkan SDK on Windows).
   - Runs `cargo tauri build --features <gpu-flag>` via `tauri-apps/tauri-action`:
     - Linux: `--features gpu-vulkan` -> `.deb` + `.AppImage`
     - macOS: `--features gpu-metal` -> `.dmg`
     - Windows: `--features gpu-vulkan` -> `.msi` + NSIS `.exe`
   - Uploads each artifact to a **draft** GitHub Release named after the tag.

The CUDA feature is not built as a release artifact. Users who want CUDA build from source; the README documents how.

## Reviewing the draft release

After the workflow finishes (typically 15-25 minutes wall-clock):

1. Visit the repo's [Releases page](https://github.com/v3rbalgit/ptt-transcriber/releases).
2. The top entry is the new draft, marked "Draft".
3. Assets should include:
   - One or two Linux artifacts (`.deb`, `.AppImage`)
   - One macOS artifact (`.dmg`)
   - Two Windows artifacts (`.msi`, `.exe`)
4. Download the artifact for your platform and smoke-test the install:
   - Does it install cleanly?
   - Does the app launch?
   - Does the tray icon appear?
   - Does the configured hotkey trigger a transcription end-to-end?
   - Does the settings window open and save without error?
5. If everything works, edit the draft to flesh out release notes (GitHub auto-populates a commit list; replace it with the `CHANGELOG.md` section you just dated), then hit "Publish release".
6. If something is broken, **don't publish**. Delete the draft, delete the tag (`git tag -d v0.2.0 && git push origin :refs/tags/v0.2.0`), fix the issue on `main`, and re-run `cargo release minor --execute`. `cargo-release` will pick up where the version left off.

## Post-release

- [ ] Verify the published release is visible on the repo's Releases page.
- [ ] `git pull` on your local `main` so you have the release commit and tag locally.
- [ ] If this release changed install instructions, update `README.md` on `main` in a follow-up commit -- not retroactively in the release notes.
- [ ] Start adding entries to `## [Unreleased]` in `CHANGELOG.md` as work on the next version lands.

## Recovering from common failures

**`cargo release` fails during `cargo build` / `cargo test`.**
Fix the failing code on `main` first, commit normally, then retry `cargo release`. No partial release state is left behind -- `cargo-release` refuses to commit if verify fails.

**`cargo release` pushes the commit + tag but the release workflow fails.**
The commit and tag are already on `main`. Options:
1. If the failure was a transient CI issue, re-run the workflow from the Actions tab.
2. If the failure was a real bug in the code, roll forward: fix on `main`, bump to the next patch version with `cargo release patch --execute`.
3. If you want to retract the tag entirely, delete it locally and remotely as above, delete the draft release, fix the issue, and cut a fresh release. Avoid this unless necessary; published tags should stay immutable.

**CHANGELOG.md has uncommitted edits when you run `cargo release`.**
`cargo-release` refuses to proceed on a dirty tree. Commit or stash first.

**The `verify-tag` job fails with "Tag does not descend from origin/main".**
You tagged from a branch that hasn't been merged. Either merge the branch to `main` first, or delete the tag and redo the release from `main`.

**The `verify-tag` job fails with "Tag does not match Cargo.toml".**
You bumped `Cargo.toml` manually but forgot to tag, or tagged manually with a wrong version. Use `cargo release` -- that's precisely what prevents this class of mistake.
