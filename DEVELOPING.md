# Developing Asteria

Asteria is in early development. The current launcher is a small Tauri demo UI
(`src-tauri/` + `src/ui/`) that manages local users, sets up the vendored LawinServer
backend (`src/dlls/lawinserver/`), starts it, launches a headless Erbium host and starts
the 24.30 game client with Cobalt injected.

## Stack

- Launcher: Tauri (Rust) on Windows x64, fresh frontend (no Athena layout).
- Local backend: Node.js. npm lockfile (`package-lock.json`) is committed.
- Local game server: Erbium-derived, plus matchmaker/backend projects listed in
  `THIRD_PARTY_NOTICES.md`.
- Persistence: profile/config/stats under `%APPDATA%\Asteria`; MongoDB local service
  (see `docs/feature-list.md`).
- Target: build 24.30 only, offline/loopback only.

## Requirements (expected)

- Windows 11 x64 (other OSes are not targeted at this time).
- Rust toolchain (stable, MSVC target) and Tauri prerequisites.
- Node.js LTS with npm.
- MongoDB local instance for the backend.
- A legally obtained Fortnite 24.30 build.

## Getting started

```powershell
git clone https://github.com/psi00/asteria
cd asteria
cargo run --manifest-path src-tauri/Cargo.toml
cargo build --release --manifest-path src-tauri/Cargo.toml
```

The launcher is a Tauri v2 app (`src-tauri/`, Rust) with a plain static HTML/JS
frontend (`src/ui/`) embedded at build time; no npm bundler or JS framework. npm is
only used by the Node backend (`src/dlls/lawinserver`) to install its dependencies.

Demo flow:

1. Set **Game dir** to the extracted 24.30 build root (contains `FortniteGame` and `Engine`).
2. Set **DLLs dir** to a folder containing `Erbium.dll` and `cobalt.dll` (optional client
   DLLs such as `ErbiumClient.dll`, `SyndicateClient.dll`, `SyndicatePadAssist.dll`,
   `SyndicateConsoleRecovery.dll`, `SyndicateMenu.dll` are injected if present).
3. Confirm the backend source dir points at `src/dlls/lawinserver` (auto-detected).
4. Create a user.
5. Click **Setup backend** (copies the backend to `%APPDATA%\Asteria\backend`, installs
   npm dependencies and writes `Config/config.ini` with the selected display name).
6. Click **Play**: starts LawinServer on `127.0.0.1:3551` (its built-in XMPP/matchmaker
   listens on port 80), starts a headless host, injects `Erbium.dll` after the frontend
   loads and waits for game port 7777, then starts the client, injects `cobalt.dll` while
   suspended and resumes it. **Stop** kills every child process; closing the game does too.

The demo stores its config in `%APPDATA%\Asteria\config.json` and session logs under
`%APPDATA%\Asteria\logs\`. Frontend changes require a rebuild because the UI is embedded
at compile time.

## Repository notes

- Git object format is SHA-256 (`extensions.objectformat=sha256`). Older Git tooling may
  not support it; use a recent Git.
- Line endings: `.gitattributes` normalises the repo to LF; `.editorconfig` enforces
  indent and EOL on save.
- Do not commit game builds, Epic assets, secrets, or runtime directories (`.gitignore`).

## Before opening a PR

- Open a PR for features, bugfixes, and major repo changes; trivial docs/chore commits
  may go straight to `main`. One logical change per PR.
- Branch names: `feat/`, `fix/`, `docs/`, `chore/` slug.
- Commit subject <= 72 chars, imperative.
- Run format/lint for the code you touched once tooling exists.
- Verify offline behaviour and avoid dead toggles.

See `AGENTS.md`, `CONTRIBUTING.md`, and `docs/feature-list.md`.
