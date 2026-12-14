# Architecture

MySlicer 0.1.6 is a Tauri desktop app. Rust owns files, slicing, and printers. The window owns interaction and undo. They share one project JSON shape and one settings catalog.

```mermaid
flowchart LR
  subgraph desktop [apps/desktop]
    UI[React UI]
    Tauri[Tauri commands]
  end
  subgraph crates [Rust workspace]
    Core[myslicer-core]
    Slicer[myslicer-slicer]
    Bambu[myslicer-bambu]
  end
  UI --> Tauri
  Tauri --> Core
  Tauri --> Slicer
  Tauri --> Bambu
  Slicer --> Core
  Slicer --> Orca[OrcaSlicer process]
  Bambu --> Printer[Printer MQTT and FTPS]
  Bambu --> Cloud[Bambu Cloud HTTPS]
```

## Modules

| Module | Owns | Does not own |
| --- | --- | --- |
| `myslicer-core` | Project model, STL and 3MF, placement, catalog export, G-code layer parse, project zip | Network, processes, UI |
| `myslicer-slicer` | OrcaSlicer argv, preset search, process runner | Mesh math |
| `myslicer-bambu` | MQTT codec, status merge, SSDP parse, FTPS, cloud HTTP | Project files |
| `apps/desktop` | Window, undo, viewport, Tauri commands, keychain | Slicing math |

Preview meshes are a small binary (`MYSL`, version, float positions) written by core and read by the UI through Tauri's asset protocol. The file that is sliced stays an STL inside the project, so the preview's f32 rounding is not what the slicer sees.

## Slice flow

```mermaid
sequenceDiagram
  participant UI
  participant App as Tauri command
  participant Core
  participant Orca as OrcaSlicer
  UI->>App: slice(project)
  App->>Core: write 3MF and JSON overrides
  App->>Orca: argv, no shell
  Orca-->>App: exit code and output.3mf
  App->>Core: read slice_info.config
  App-->>UI: time, grams, warning, log tail
```

`--load-settings` is `process.json;printer.json` as one argument. `--load-filaments` is one JSON per filament. `--slice 0` slices every plate in the file. The file has one plate.

If the person selected an Orca printer preset, that file replaces our printer JSON. The warning text says which of the two paths was used.

## Printer flow

```mermaid
sequenceDiagram
  participant UI
  participant App as Tauri command
  participant Bambu as myslicer-bambu
  participant Printer
  UI->>App: connect(serial)
  App->>Bambu: TLS MQTT, user bblp
  Bambu->>Printer: SUBSCRIBE report, pushall
  Printer-->>Bambu: JSON reports
  UI->>App: send sliced file
  App->>Bambu: FTPS STOR, then project_file
  Bambu->>Printer: MQTT publish QoS 1
  Printer-->>Bambu: PUBACK
```

LAN MQTT accepts the printer's self-signed certificate and skips hostname checks, because the certificate is not issued for the IP. Cloud MQTT to `us.mqtt.bambulab.com`, `eu.mqtt.bambulab.com`, or `cn.mqtt.bambulab.com` keeps normal certificate checks. The EU HTTP host is `api.bambulab.com`, the same host OpenBambuAPI documents for the global API. The China host is `api.bambulab.cn`.

Discovery listens on UDP 2021, which is the port current printers announce on. The `Host` header inside the packet still says `239.255.255.250:1990`. That header is not the socket.

## Data

A project is version 1:

- `plate` — default Bambu Lab X2D, 256 × 256 × 261 mm from the OrcaSlicer 0.4 mm nozzle preset, origin front-left. Projects saved at 260 mm still open. Other machines use the bed from the vendor library.
- `objects[]` — STL path, center, bounds, position, rotation in degrees, scale, filament index.
- `process` — catalog ids to JSON values.
- `filaments[]` — material, `#RRGGBB` color, optional spool id, filament settings.

A vertex `v` becomes `R(S(v - center)) + position`, with `R = Rz · Ry · Rx`. Rust and TypeScript both assert `shared/fixtures/transforms.json`.

App config (printers without secrets, spools, AMS slots, optional Orca paths) is `config.json` in the OS config directory. Secrets are separate.

The X2D profile records the published main-nozzle volume, 300 °C nozzle, 120 °C bed, 65 °C chamber, dual nozzles, and camera port 322. The auxiliary nozzle's smaller shared volume is not a second plate in this version. Dual-nozzle toolpaths are whatever the selected Orca preset already does.

## ADRs

### ADR-001 — Tauri 2, React, and a Rust workspace

**Status:** accepted.

**Decision:** Tauri 2 for the window, React and TypeScript for the UI, Rust for files and protocols.

**Why:** The UI is form-heavy and a 3D view. three.js is the practical viewer and is MIT. Tauri uses the system web view, so the Mac and Windows shells stay one project without shipping a browser. Rust is a good fit for the binary formats and for running OrcaSlicer without a shell. Electron would also be cross-platform and would add a second Chromium. Qt would put the UI in C++ next to a slicer we are deliberately not forking. A fully native Swift and WinUI pair would split the UI on day one.

**Consequences:** Linux can compile the shell with WebKitGTK, which CI does, but the product targets are macOS and Windows. Tauri's asset protocol must stay enabled. The `protocol-asset` Cargo feature has to match the config.

### ADR-002 — OrcaSlicer as a separate process

**Status:** accepted.

**Decision:** Do not link libslic3r. Resolve the user's OrcaSlicer binary and pass a 3MF plus JSON.

**Why:** libslic3r and OrcaSlicer are AGPL-3.0. Linking them would license the whole distributed app under AGPL. A command-line boundary keeps MySlicer MIT and keeps the slicer someone else's maintained program. Bambu printers accept the 3MF package OrcaSlicer already writes. Writing our own slicer would not be equivalent to Bambu Studio.

**Consequences:** Slice fails until OrcaSlicer is installed. Start G-code is only as good as the preset the user points at, or as OrcaSlicer's defaults. CI does not download OrcaSlicer. A fake runner tests the orchestration.

### ADR-003 — Clean-room printer client

**Status:** accepted.

**Decision:** Implement MQTT, FTPS, SSDP, and the cloud calls in this repo from the public protocol notes. Do not vendor another client.

**Why:** The wire format is documented. Owning the codec lets tests speak to a local TCP server. Copying another project would drag its license and its bugs in.

**Consequences:** The FTPS data connection reuses the TLS session with one documented `unsafe` openssl call. Camera port 322 is the enclosed-printer RTSPS port, not a measurement from an X2D. Cloud login cannot finish authenticator-app two-factor.

### ADR-004 — Shared core, thin platform layer

**Status:** accepted.

**Decision:** One workspace. macOS and Windows differences are install paths, the Windows vendored OpenSSL feature, and Unix `SO_REUSEPORT`.

**Why:** A second UI or a second protocol stack would drift. npm scripts and cargo are the commands so Windows does not depend on bash.

**Consequences:** `cargo test --workspace` compiles Tauri and therefore needs WebKit on Linux CI. The first Windows build compiles OpenSSL.

### ADR-005 — Secrets in the keychain

**Status:** accepted.

**Decision:** Access codes and cloud tokens use the `keyring` crate (macOS Keychain, Windows Credential Manager, Linux Secret Service). If that cannot be opened, fall back to a `0600` file and say so. Never store the cloud password.

**Why:** These values unlock the printer. A world-readable config file is the wrong default. The fallback exists because a headless test machine may not have a secret service, and hiding that failure would be worse.

### ADR-006 — One settings catalog

**Status:** accepted.

**Decision:** `shared/settings-catalog.json` is the list of editable values, their groups, and whether they are basic or advanced. Rust exports Orca keys from it. The UI searches it.

**Why:** Two lists would disagree about defaults and about which keys exist.

**Consequences:** A new Orca key is a catalog edit plus a test, not a one-off string in the UI.

### ADR-007 — One plate in 0.1.0

**Status:** superseded in 0.1.1. Projects have named plates. Slice sends only the objects on the active plate. `--slice 0` is still correct because that 3MF contains one build.

**Decision:** The 0.1.0 project had one plate. `--slice 0` stayed correct because the 3MF contained one build.

**Why:** OrcaSlicer's multi-plate files are a Bambu extension. Writing that format incorrectly would send the wrong plate to the printer. Filtering objects is the honest version of multiple plates.

### ADR-008 — Bundle OrcaSlicer and use AGPL-3.0

**Status:** accepted for 0.1.1.

**Decision:** Pin OrcaSlicer 2.5.3 at `40c05129f566f3aef354ef4f9a6b3761fc678365` as the submodule `third_party/OrcaSlicer`. CI builds it with the upstream scripts and copies the result into the app bundle. MySlicer is AGPL-3.0-only.

**Why:** The distributed app has to slice without a second install. Shipping the engine makes the combined work a covered work under AGPL section 5. An MIT license would be wrong. Building from the pinned source, and caching `deps/build` and `build` in CI, keeps the binary reproducible.

**Consequences:** The first bundle job on a runner is a long C++ build. Later jobs reuse the cache. Developers run `npm run build:engine` once. The app prefers that bundled binary over any OrcaSlicer that happens to be installed.

## Printer connectors

A connector reports what it can do: discovery, LAN connect, cloud sign-in, status, upload, start, pause, stop, camera, and AMS slots. The window shows cloud, camera, and AMS controls only when those flags are set.

`BambuConnector` in `crates/myslicer-bambu` is the first implementation. It uses the LAN MQTT client, FTPS upload, SSDP discovery, and the cloud HTTP calls already in that crate. A later vendor is a new crate that implements `PrinterConnector` and `PrinterSession`. Moonraker, OctoPrint, and PrusaLink are the likely next protocols. They are not implemented.

Machine beds, filament names, and process names are read from OrcaSlicer's vendor indexes under `resources/profiles`. The built-in X2D profile remains the default when a project does not name another machine. Its height is 261 mm, matching `Bambu Lab X2D 0.4 nozzle.json`.

## Open risks

- No X2D was on the network used to write this version. LAN commands match the published protocol and pass against local stand-ins. A real printer can still reject the FTPS session or the `project_file` body.
- The X2D camera might not be RTSPS on port 322. The snapshot fails visibly if it is not.
- OrcaSlicer ships a Bambu Lab X2D machine model. Slicing without a selected preset still uses the plate size plus OrcaSlicer's default start G-code.
- Cloud endpoints can change without notice. Failures include the HTTP status.
- Release builds are unsigned. Gatekeeper and SmartScreen will warn until the steps in [development.md](development.md) are followed.
