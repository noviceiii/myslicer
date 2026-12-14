# Requirements

Derived from [use-cases.md](use-cases.md). **MVP** is version 0.1.0. **Later** is not in this version.

## Functional

| ID | Requirement | Priority | Use case |
| --- | --- | --- | --- |
| FR-01 | Discover Bambu printers on the LAN with the documented SSDP M-SEARCH and NOTIFY format, and report a bind failure separately from "none found". | MVP | UC-01 |
| FR-02 | Add a printer by address, serial, and access code. | MVP | UC-02 |
| FR-03 | Sign in to Bambu Cloud for US, EU, and CN, including the emailed verification code, and list bound devices. | MVP | UC-03 |
| FR-04 | Show gcode state, progress, temperatures, layer, and job name from MQTT reports, merging partial reports. | MVP | UC-04, UC-13 |
| FR-05 | Import binary and ASCII STL, and 3MF meshes with build transforms. Reject 3MF components with an explanation. | MVP | UC-05 |
| FR-06 | Import STEP. | Later | UC-05b |
| FR-07 | Move, rotate, lay flat, seat on the bed, and arrange on the 256 × 256 mm plate. Warn when a part overhangs the plate. | MVP | UC-06 |
| FR-08 | One plate per project. | MVP | UC-07 |
| FR-09 | More than one build plate, using OrcaSlicer's plate metadata. | Later | UC-07 |
| FR-10 | Enable supports, choose tree or normal, and set the overhang angle. Painted supports are later. | MVP | UC-07 |
| FR-11 | Slice by running an installed OrcaSlicer, then show time and filament weight from `slice_info.config`. | MVP | UC-08 |
| FR-12 | Preview one layer of absolute G-code. Reject G91. | MVP | UC-08 |
| FR-13 | Store spools and map up to four AMS slots. Reject a print that needs more than four mapped colors. | MVP | UC-09, UC-10 |
| FR-14 | Ship PLA, PETG, ABS, ASA, and TPU temperature presets inside X2D limits. | MVP | UC-11 |
| FR-15 | Upload a sliced 3MF over implicit FTPS and start it with `project_file`. | MVP | UC-12 |
| FR-16 | Pause, resume, and stop, and surface a missing acknowledgement. | MVP | UC-13 |
| FR-17 | Grab one chamber JPEG with ffmpeg when it is installed. | MVP | UC-14 |
| FR-18 | Decode a live camera stream in the window. | Later | UC-14 |
| FR-19 | Notify when a job finishes while the window is in the background. | Later | UC-15 |
| FR-20 | Save and open a `.myslicer` project package. | MVP | UC-16 |
| FR-21 | Export process and filament overrides with real OrcaSlicer keys. | MVP | UC-17 |
| FR-22 | Optionally pass a user-supplied OrcaSlicer printer preset. | MVP | UC-18 |
| FR-23 | Insert a 20 mm cube without an external file. | MVP | UC-05 |

## Usability

| ID | Requirement | Priority |
| --- | --- | --- |
| UR-01 | Group work into Prepare, Preview, Printers, and Filament. | MVP |
| UR-02 | Hide advanced settings until one toggle, or until search selects them. | MVP |
| UR-03 | Search settings by label, description, group, and id from one field (`Cmd/Ctrl+K`). | MVP |
| UR-04 | Default a new project to 0.20 mm layers, two walls, 15% gyroid, supports off, PLA at 220 °C / 55 °C. | MVP |
| UR-05 | Undo and redo project edits, including a completed drag. At least 50 steps. | MVP |
| UR-06 | Show errors as sentences that name the cause (missing file, slicer exit code, HTTP status, plate overflow). | MVP |
| UR-07 | Use the system font, a native title bar, and labeled navigation on macOS and Windows. | MVP |
| UR-08 | Keyboard focus rings and labels on form controls. Respect `prefers-color-scheme`. | MVP |
| UR-09 | Drive the 3D view fully from the keyboard. | Later |

## Non-functional

| ID | Requirement | Priority |
| --- | --- | --- |
| NFR-01 | One codebase for macOS and Windows. Platform differences are `cfg` and documented install paths. | MVP |
| NFR-02 | macOS Apple Silicon build in CI. Windows x64 build in CI. | MVP |
| NFR-03 | Do not link or vendor libslic3r. Invoke OrcaSlicer out of process. | MVP |
| NFR-04 | Rust tests and Vitest pass in CI on Ubuntu, macOS, and Windows. | MVP |
| NFR-05 | Store access codes and cloud tokens in the OS keychain. Do not store the cloud password. Do not log secrets. | MVP |
| NFR-06 | Reject zip entries that escape the archive. Cap MQTT packet size. | MVP |
| NFR-07 | English source, comments, and docs. Semantic version `x.y.z` with tags that have no `v` prefix. | MVP |
| NFR-08 | A new contributor can install, test, run, build, and sign using [development.md](development.md) without a bash-only script. | MVP |
| NFR-09 | Unsigned release artifacts from GitHub Actions. Local signing steps are documented. | MVP |
| NFR-10 | Code signing inside the release workflow when certificates exist as secrets. | Later |
