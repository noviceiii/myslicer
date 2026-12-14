# Research

This note records the design rules MySlicer 0.1.0 follows, what is painful in Bambu Studio and OrcaSlicer, and how the project avoids the usual failures of AI-assisted development. It is not a general survey.

## Usability rules that changed the product

**Progressive disclosure.** People slice the same way most of the time: layer height, walls, infill, supports, brim, temperatures. Those sit in the prepare column. Retraction, elephant-foot compensation, skirt distance, and speeds are `advanced` in `shared/settings-catalog.json` and stay hidden until one toggle, Show advanced (`Cmd/Ctrl+J`). Search is the other door: typing "retraction" lists the advanced row even while the toggle is off, and choosing it turns the toggle on and focuses the field. That is one action, which is the requirement.

**Nielsen's heuristics, applied to this window.**

- Visibility of status: the top bar says whether OrcaSlicer was found and whether a printer is connected. Slice progress is the button label "Slicing with OrcaSlicer…". A printer error from MQTT is a banner, not a silent badge.
- Match the real world: the default plate is the X2D volume from the OrcaSlicer 0.4 mm nozzle preset, 256 × 256 × 261 mm, front-left origin, Z up. Filament names are PLA, PETG, ABS, ASA, and TPU.
- User control: undo and redo cover project edits, including a drag. Delete removes the selection. Slice does not start a print by itself.
- Consistency: Prepare, Preview, Printers, and Filament are the only top-level places. macOS and Windows share them. Shortcuts use Command on macOS and Ctrl on Windows (`CmdOrCtrl` in the menu).
- Error prevention: an object past the plate edge is called out before slicing. Arrange reports names that do not fit instead of stacking them. A missing OrcaSlicer path is described, not replaced with a fake toolpath.
- Recognition rather than recall: the empty prepare column says what to do next. Printer discovery fills the add form.
- Flexibility: search, menus, and buttons all reach the same actions.
- Aesthetic and minimalist design: one accent color, a native title bar, and no second toolbar of icons without labels. The rail uses words.
- Help users recognize, diagnose, and recover: errors name the file, the exit code, or the HTTP status. "Something went wrong" is not used.
- Help: the Help menu opens the shortcut list in the window. There is no external help site in this version.

**Platform guidelines.** Apple's Human Interface Guidelines ask for the system menu bar, standard edit commands, and the system font. The window uses a normal title bar so the traffic lights stay where macOS puts them. Windows guidance (WinUI, and the older Windows UX guidelines) asks for text labels, Segoe UI, and Ctrl shortcuts. The font stack is `-apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif`, so each OS gets its own face. Dialogs are the Tauri dialog plugin, which is the native file picker.

**Accessibility.** WCAG 2.2 AA is the target for the chrome, not a formal audit. Muted text is `#5c564c` on `#f4f1ea` in light mode and `#c4bdb0` on `#161513` in dark mode, both above 4.5:1. Every control is a real `button`, `input`, or `select` with a label. Focus rings are 2px. The setting search is a dialog. `prefers-color-scheme` switches the palette. `prefers-reduced-motion` is respected by not adding motion in the first place. The 3D view is not fully keyboard-operable yet. Position, rotation, and the other fields are, so a part can be placed without the pointer. That gap is listed in the requirements as later work.

Sources: Nielsen Norman Group, "10 Usability Heuristics for User Interface Design"; Apple Human Interface Guidelines (menus, typography, windows); Microsoft WinUI design principles; W3C WCAG 2.2.

## Bambu Studio and OrcaSlicer

Both are capable and dense. The pain is the density, not missing features.

- Process, filament, printer, and plate settings share one scrolling property grid. A first print requires hunting. MySlicer splits Prepare, Preview, Printers, and Filament, and defaults the grid to about a dozen rows.
- Advanced and beginner values are intermixed, or hidden behind a global "develop mode" that also reveals dangerous machine limits. MySlicer hides advanced process values only, and does not offer a free-form printable height. The X2D volume is fixed in the profile so a typo cannot tell the slicer the printer is taller than it is.
- There is no setting search in daily use that also reveals the hidden row. MySlicer search does.
- Undo of a move is inconsistent across tools. MySlicer keeps one history for the project document.
- Failures from the slicer or the printer are often a code in a log. MySlicer surfaces OrcaSlicer's exit status and the tail of its output, and the printer's MQTT error, in a banner.
- Bambu Studio's cloud login, LAN access code, and AMS mapping are powerful and easy to mis-set. MySlicer stores the access code in the keychain, never the password, and builds the 5-element `ams_mapping` array the public protocol describes instead of asking the user to type it.
- The apps are large C++ codebases. MySlicer does not fork them. It runs OrcaSlicer.

OrcaSlicer is still the slicer of record because it already knows Bambu start G-code, tree supports, and the `.gcode.3mf` package the printer accepts. Rebuilding that would be a worse product.

## AI-assisted development, and what this repo does about it

These are the failures that show up when an agent generates a whole app. Each line says what this repository does instead.

| Failure | What we do |
| --- | --- |
| Hallucinated packages and APIs | Dependencies were added with cargo and npm so the lockfiles resolve real versions (Tauri 2.13.1, three.js from the registry, `ureq` 2.12, `suppaftp` was not used because its implicit-FTPS API has moved). Orca flags are the ones on the OrcaSlicer CLI wiki: `--slice`, `--export-3mf`, `--load-settings`, `--load-filaments`. MQTT and FTP were compiled and covered by tests, including a TCP MQTT handshake and an FTP upload to a local server. |
| Placeholder code presented as done | STEP import tessellates with OpenCascade or returns the library's error. A missing OrcaSlicer binary is an error, not a fake G-code file. Camera capture fails with a sentence if ffmpeg is missing. Boolean on a non-convex mesh is an error, not a silent no-op. |
| Swallowed errors | Library paths use `Result`. Discovery returns a bind error for UDP 2021 instead of an empty list. A non-zero OrcaSlicer status includes stderr. Cloud HTTP errors include the status and the `message` field, and not the password. A corrupt settings file is reported and is not overwritten. |
| Untested code | `cargo test --workspace` covers core, slicer orchestration with a fake runner, and the protocol. Vitest covers search, undo, transforms, and the mesh header. CI runs both on Ubuntu, macOS, and Windows. |
| Over-engineering | One plate, one history stack, one settings catalog. No plugin system, no second UI toolkit, no custom title bar. |
| Inconsistent architecture | Domain types live in Rust. The UI sends the same `Project` JSON. Platform `cfg` is limited to install paths, `SO_REUSEPORT`, and the Windows OpenSSL feature. |
| Security gaps | Access codes and cloud tokens go to the OS keychain, with a `0600` file only if the keychain cannot be opened. LAN TLS verification is off because the printer certificate is self-signed and does not match the IP. That choice is documented and is not used for cloud MQTT. Logs redact secrets. 3MF and project zip reads reject unsafe paths (`ZipArchive::enclosed_name`). Preview and MQTT packets are size-capped. The asset protocol is scoped to home, app data, temp, documents, downloads, and desktop. |
| License mistakes | libslic3r is AGPL-3.0. It is not linked or copied. `THIRD_PARTY.md` states the arm's-length CLI boundary and the obligation if that changes. OpenCascade was not added, so its LGPL WASM build is not in the app. |

The check that matters is `npm test` and `npm run lint` on a clean tree. A green run does not prove a printer accepts a file. Hardware tests are called out as an open risk in the architecture note.
