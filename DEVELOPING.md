# Developing Asteria

Asteria is in early planning. No application code has landed yet, so build and run
instructions are placeholders until the launcher/backend scaffolding merges. This file
records the confirmed stack and conventions so scaffolding can follow them.

## Stack

- Launcher: Tauri (Rust) on Windows x64, fresh frontend (no Athena layout).
- Local backend: Node.js. npm lockfile (`package-lock.json`) is committed.
- Local game server: Erbium-derived, plus matchmaker/backend projects listed in
  `THIRD_PARTY_NOTICES.md`.
- Persistence: profile/config/stats under `%APPDATA%\Asteria`; MongoDB local service
  (see `docs/feature-list.md`).
- Target: build 24.30 only, offline/loopback only.

## Requirements (expected)

- Windows 11 x64 (reference machine: Ryzen 7 5800X, 16 GB RAM, RTX 3060).
- Rust toolchain (stable, MSVC target) and Tauri prerequisites.
- Node.js LTS with npm.
- MongoDB local instance for the backend.
- A legally obtained Fortnite 24.30 client — not distributed here.

## Getting started

```powershell
git clone https://github.com/psi00/asteria
cd asteria
```

Build/dev commands will be added when `package.json` and `src-tauri/` land. Do not invent
alternate scripts in docs; update this section in the same PR as the scaffolding.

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
