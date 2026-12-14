# Third-party software

MySlicer's own source is MIT, in [LICENSE](LICENSE). The programs and libraries below are used as named, and their licenses stay with them.

## Slicing engine

OrcaSlicer, and the libslic3r code it inherited from Bambu Studio, PrusaSlicer, and Slic3r, is GNU Affero General Public License version 3.

MySlicer does not copy that source, does not link it, and does not ship the OrcaSlicer binary. The app builds a 3MF and a few JSON overrides, then starts the OrcaSlicer executable the user installed, with arguments and with files as the only interface. The FSF treats two programs that communicate at arm's length through a command line as separate works. That is the approach used here.

If a later version vendors OrcaSlicer, links libslic3r, or ships a modified OrcaSlicer binary, the combined work that is distributed must be released under AGPL-3.0, with the corresponding source. Do not add that dependency under the MIT license.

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
