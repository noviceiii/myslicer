# Third-party software

MySlicer is AGPL-3.0-only. The license text is [LICENSE](LICENSE).

## Slicing engine

OrcaSlicer 2.5.3, commit `40c05129f566f3aef354ef4f9a6b3761fc678365`, is a git submodule at `third_party/OrcaSlicer`. It is GNU AGPL version 3, the same license as this repository. libslic3r came to OrcaSlicer through Bambu Studio, PrusaSlicer, and Slic3r, also AGPL-3.0.

The app builds that source with the upstream `build_release_macos.sh`, `build_win.bat`, or `build_linux.sh`, then runs the resulting executable as a bundled program. Corresponding source is this repository plus the pinned submodule. Do not replace the submodule with a binary-only drop.

OrcaSlicer: <https://github.com/OrcaSlicer/OrcaSlicer> (AGPL-3.0).

## Bambu protocol

Message shapes follow the public OpenBambuAPI notes (<https://github.com/Doridian/OpenBambuAPI>, GNU Free Documentation License). This repository implements its own client. It does not copy Bambu Studio, the Bambu networking plugin, or other client implementations.

The Bambu cloud HTTP API is unofficial. Requests are the documented login, preference, and device-bind calls. Passwords are not stored. Tokens are stored in the system keychain.

## Libraries in this repository

| Component | Use | License |
| --- | --- | --- |
| Tauri 2 | Desktop window, menus, asset protocol | MIT OR Apache-2.0 |
| tauri-plugin-dialog, tauri-plugin-notification | File dialogs and notifications | MIT OR Apache-2.0 |
| React, Vite, TypeScript | User interface | MIT |
| three.js | Plate viewport | MIT |
| occt-import-js 0.0.23 | STEP tessellation (OpenCascade) | LGPL-2.1 |
| manifold-rust 0.19.8 | Mesh booleans, hole repair, and text extrusion | Apache-2.0 |
| ttf-parser 0.25 | Roboto outline reading for emboss | MIT OR Apache-2.0 |
| Roboto Regular | Emboss typeface, `crates/myslicer-core/fonts/` | Apache-2.0 |
| serde, serde_json, thiserror | Data and errors | MIT OR Apache-2.0 |
| zip | 3MF and project packages | MIT |
| quick-xml | 3MF model XML | MIT |
| uuid | Ids | MIT OR Apache-2.0 |
| native-tls | LAN and cloud MQTT TLS | MIT OR Apache-2.0 |
| openssl | FTPS, including session reuse | Apache-2.0 |
| socket2 | SSDP discovery socket | MIT OR Apache-2.0 |
| ureq | Bambu Cloud HTTP | MIT OR Apache-2.0 |
| md5 | File checksum sent with a print | Apache-2.0 OR MIT |
| keyring | System keychain | MIT OR Apache-2.0 |
| directories | Config folder | MIT OR Apache-2.0 |
| base64 | Camera snapshot transport to the window | MIT OR Apache-2.0 |
| Biome | TypeScript format and lint | MIT |

Exact versions are in `Cargo.lock` and `package-lock.json`.

## Not included

- OpenCascade / `occt-import-js` (LGPL-2.1 for OpenCascade). STEP import is deferred so this version does not ship that WASM module.
- CuraEngine (LGPLv3). Not used. Bambu printers want the Orca/Bambu 3MF package, which OrcaSlicer already writes.
- ffmpeg. Optional and user-installed, for one camera JPEG. It is not bundled.
