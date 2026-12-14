# Use cases

Actors are the person at the computer and, where noted, the printer. Priorities match [requirements.md](requirements.md). "Now" is version 0.1.0. "Later" is not implemented.

## Printer management

**UC-01 Discover on the LAN.** Now. The person asks MySlicer to look for printers. The app listens on UDP 2021 and sends the Bambu M-SEARCH. Each announcement with a serial and an address is listed. If the port cannot be opened, the app says so and still allows adding a printer by hand.

**UC-02 Add a printer by address.** Now. The person enters a name, IP address, serial, and the access code from the printer's network screen. The code is stored in the system keychain. The password of a cloud account is not stored.

**UC-03 Add printers from Bambu Cloud.** Now, with a limit. The person signs in with email and password. If Bambu answers `verifyCode`, they enter the emailed code. Authenticator-app two-factor is reported as unsupported. After sign-in, the bound device list can be saved. Cloud status uses the regional MQTT broker. Sending a file still needs the printer's LAN address, because the file service is on the LAN.

**UC-04 See status.** Now. While connected, the window polls gcode state, progress, layer, job name, and nozzle, bed, and chamber temperatures. A dropped connection shows the client error.

## Slicing

**UC-05 Import a model.** Now for STL and 3MF. The mesh is copied into the working folder and shown on the plate, seated on the bed. 3MF component instances are rejected with a sentence, not skipped. STEP is later (UC-05b): the person exports STL or 3MF from CAD in this version.

**UC-06 Arrange, orient, and scale.** Now. Drag moves a part in X and Y. Lay flat picks a rotation that minimizes height. On bed drops the mesh to Z = 0. Numeric fields edit position and rotation. Arrange packs footprints with a gap and names anything that does not fit. Parts past the plate edge are marked.

**UC-07 Supports, plates, and profiles.** Now for one plate and for support settings (on/off, tree or normal, overhang angle). The printer profile is the X2D main nozzle volume. Multiple build plates are later, because OrcaSlicer's plate assignment lives in Bambu's extended 3MF and a wrong file would slice the wrong plate. Painted supports are later.

**UC-08 Slice and preview.** Now, when OrcaSlicer is installed. MySlicer writes a 3MF and JSON overrides and runs `orca-slicer` with `--slice 0 --export-3mf`. The result's `slice_info.config` supplies time and grams. The preview lists toolpath segments for one layer of absolute G-code. Relative G-code (`G91`) is rejected. If OrcaSlicer is missing, slicing stops with install instructions.

## Filament

**UC-09 Inventory.** Now. The person records a spool's name, material, color, and remaining grams. Empty names, bad colors, and negative weights are rejected.

**UC-10 AMS mapping.** Now for up to four slots on a saved printer, stored with the app config. The print command can carry up to four colors in the 5-element `ams_mapping` array from the public protocol. More than four colors is an error, not a truncated map. The X2D can physically hold more AMS units. That larger mapping is later.

**UC-11 Filament profiles.** Now. PLA, PETG, ABS, ASA, and TPU presets set nozzle and bed temperatures inside the X2D limits (300 °C nozzle, 120 °C bed). The prepare column edits those temperatures. They are exported as Orca filament keys, including `filament_colour`.

## Print jobs

**UC-12 Send a job.** Now on LAN. The sliced `.gcode.3mf` is uploaded with implicit FTPS (user `bblp`) and then started with `print.project_file`. If the upload works but the MQTT session is down, the app says the file is on the printer and the print was not started.

**UC-13 Watch and control.** Now. Pause, resume, and stop are MQTT commands and wait for an acknowledgement. Progress comes from the merged status report.

**UC-14 Camera.** Partial. If ffmpeg is on `PATH`, the app requests one JPEG from `rtsps://` port 322, the stream used by enclosed X1-class printers. The X2D has a 1080p chamber camera. This port is an assumption until a capture from an X2D says otherwise. The access code is redacted if ffmpeg prints the URL. Live video in the window is later.

**UC-15 Notifications.** Later as a background service. The window shows state while it is open. The notification plugin is initialized so a later change can post when the app is not focused. 0.1.0 does not yet fire a notification on its own, because there is no reliable "job finished" signal without a long-lived watcher, and a half-wired notification would be a false success.

## Projects and profiles

**UC-16 Projects.** Now. Save writes a `.myslicer` zip with `project.json` and the STL files. Open restores the project. Paths inside the archive must stay inside the package.

**UC-17 Process profiles.** Now. Defaults are a 0.20 mm layer, two walls, 15% gyroid, supports off, auto brim. The person edits them. Unknown setting ids are rejected at export.

**UC-18 Printer presets from OrcaSlicer.** Now as an optional file path. If the person selects an exported Orca preset, that file is the printer side of `--load-settings`. Otherwise MySlicer sends bed size, height, and nozzle diameter, and warns that start G-code comes from OrcaSlicer's own defaults.
