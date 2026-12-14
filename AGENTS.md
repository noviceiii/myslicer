# AGENTS.md

Notes for coding agents working in this repository.

## What this project is

MySlicer 0.1.7 is a cross-platform desktop slicer for the Bambu Lab X2D, licensed AGPL-3.0-only. macOS is the first fully working target. The slicer is OrcaSlicer 2.5.3 in `third_party/OrcaSlicer`, built with `npm run build:engine` and copied into the app. Do not replace that submodule with a binary.

## Stack

- Rust workspace for domain, slicing orchestration, and the Bambu protocol.
- Tauri 2 shell (`apps/desktop/src-tauri`) with a React and TypeScript UI (`apps/desktop`).
- OrcaSlicer CLI as an external process. It is AGPL-3.0 and is not vendored. See `THIRD_PARTY.md`.
- Node 20 or newer for the UI. Rust 1.100.1, pinned in `rust-toolchain.toml`.

## Layout

- `crates/myslicer-core` — projects, meshes, placement, settings catalog, 3MF, G-code preview parsing.
- `crates/myslicer-slicer` — OrcaSlicer command line and process runner.
- `crates/myslicer-bambu` — LAN MQTT, FTPS upload, SSDP discovery, cloud HTTP.
- `apps/desktop` — UI and Tauri commands. Platform differences stay in Rust `cfg` blocks (install paths, file modes).
- `shared/` — settings catalog and fixtures used by both Rust and TypeScript tests.
- `docs/` — research, use cases, requirements, architecture, development setup.

## Commands

From the repository root, on macOS or Windows:

- `npm test` — Rust tests and Vitest.
- `npm run test:rust` — `cargo test --workspace`.
- `npm run test:ui` — Vitest.
- `npm run typecheck` — `tsc --noEmit`.
- `npm run dev` — Tauri dev window.
- `npm run build` — Tauri bundle for the current OS.
- `npm run lint` — Clippy with warnings denied, then Biome.
- `cargo fmt --all` — Rust format.

Do not add bash-only scripts for steps Windows developers must run. npm and cargo are the interface.

## Conventions

- Code and comments are English.
- User-facing errors are complete sentences and include the cause. Do not discard a `Result`.
- Do not invent crate versions or slicer flags. Check the registry or the OrcaSlicer CLI wiki before adding a dependency or a flag.
- Settings that reach OrcaSlicer come from `shared/settings-catalog.json`. Add a key only when it is a real Orca/PrusaSlicer option.
- Object transforms are defined once. Rust and TypeScript both test `shared/fixtures/transforms.json`.
- Secrets (access codes, cloud tokens) go through `state.rs`. Do not log them. Camera and ffmpeg errors pass through `redact`.
- Version is `0.1.7` in the workspace and the UI package. Tags are plain `x.y.z`, with no `v` prefix.

## Pitfalls

- Tauri needs the `protocol-asset` feature because the UI loads preview meshes through the asset protocol. `cargo check` fails if that feature is removed while `tauri.conf.json` enables the protocol.
- On macOS, the `openssl` crate needs Homebrew OpenSSL on `PKG_CONFIG_PATH`. Windows uses the vendored OpenSSL feature. Linux CI uses system OpenSSL and WebKitGTK.
- Bambu LAN TLS certificates are self-signed and are not valid for the printer IP. LAN MQTT turns verification off. Cloud MQTT keeps normal verification.
- FTPS data connections must reuse the TLS session. That call is the one `unsafe` block in `crates/myslicer-bambu`, because the openssl crate marks `set_session` unsafe.
- Printer discovery binds UDP 2021. If that fails, show the error. An empty list is only for a timeout with no announcements.
- A standard 3MF has one build plate. Do not pretend to drive OrcaSlicer's multi-plate metadata until that format is written on purpose.
- OrcaSlicer may still be missing an X2D system preset. The app then sends bed size and nozzle size only, and the UI says that start G-code comes from OrcaSlicer's defaults.
- `cargo test --workspace` compiles the Tauri shell. On Linux that needs WebKitGTK 4.1.
