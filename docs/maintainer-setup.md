# Maintainer setup

One-time GitHub repo configuration not covered by files in the repo. Do these once after cloning to GitHub; revisit if you fork or transfer the repo.

## Branch protection on `main`

**Repo Settings -> Branches -> Add branch protection rule**

- **Branch name pattern**: `main`
- **Require a pull request before merging**: off (solo maintainer; direct pushes to main are fine).
- **Require status checks to pass before merging**: on.
  - Search for and select:
    - `Format check`
    - `Build, test, lint (ubuntu-latest)`
    - `Build, test, lint (macos-latest)`
    - `Build, test, lint (windows-latest)`
  - **Require branches to be up to date before merging**: on.
- **Require conversation resolution before merging**: on.
- **Require signed commits**: off by default. Turn on if you have GPG set up locally.
- **Do not allow bypassing the above settings**: off (you want to be able to push a hotfix if CI itself is broken).
- **Restrict who can push to matching branches**: leave off for a solo project.

Save the rule.

## Merge behavior

**Repo Settings -> General -> Pull Requests**

- **Allow merge commits**: off.
- **Allow squash merging**: on. Default commit message: "Pull request title and description".
- **Allow rebase merging**: on (second choice for when a squash would lose meaningful history).
- **Always suggest updating pull request branches**: on.
- **Automatically delete head branches**: on.

## Private vulnerability reporting

**Repo Settings -> Code security -> Private vulnerability reporting**: Enable.

This turns on the submit form at `/security/advisories/new` that `SECURITY.md` links to. Without it, the link 404s for anyone who tries to report an issue.

## Dependabot (optional but cheap)

**Repo Settings -> Code security -> Dependabot**:

- **Dependency graph**: on.
- **Dependabot alerts**: on.
- **Dependabot security updates**: on.

This doesn't open PRs for routine version bumps -- only security updates. Add a `.github/dependabot.yml` later if you want scheduled cargo/GitHub Actions version updates.

## Discussions (at public flip)

**Repo Settings -> General -> Features -> Discussions**: enable.

Lighter-weight than Issues for usage questions and design conversations. Link from README under "Contributing" once enabled.

## Topics and description (at public flip)

**Repo home page (not Settings) -> gear icon next to "About"**

- **Description**: one sentence -- e.g. "Local-first push-to-talk transcription utility for Linux X11, macOS, and Windows. Hold a shortcut, speak, release -- your words appear wherever you're typing."
- **Topics**: `rust`, `tauri`, `whisper`, `speech-to-text`, `dictation`, `push-to-talk`, `linux`, `macos`, `windows`, `local-first`.

## Actions permissions

**Repo Settings -> Actions -> General**:

- **Allow all actions and reusable workflows** (or at minimum, allow actions by the authors the CI/release workflows use: `actions/*`, `dtolnay/*`, `Swatinem/*`, `tauri-apps/*`, `humbletim/*`).
- **Workflow permissions**: `Read and write permissions` (the release workflow needs write access to create releases and upload artifacts via `GITHUB_TOKEN`).
