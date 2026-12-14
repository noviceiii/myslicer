# MySlicer

MySlicer is a desktop slicer for FFF printers. The slicing engine is [OrcaSlicer](https://github.com/OrcaSlicer/OrcaSlicer) 2.5.3, built from the pinned source in this repository and shipped inside the app. The first printer connector is Bambu Lab, including the X2D. The same window can load printer, filament, and process profiles from OrcaSlicer's multi-vendor library.

This is an alpha release. It is free software under [AGPL-3.0](LICENSE).

![Prepare](docs/images/prepare.png)

## Features

- Import STL, 3MF, and STEP. STEP is tessellated in the window.
- Place parts on one or more plates, lay them flat, arrange them, and undo.
- Emboss text from Roboto outlines, measure a mesh, cut on a plane, and run union, subtract, and intersect. Open meshes are repaired before a Boolean.
- Paint supports, seams, fuzzy skin, filament color, and brim ears. Arrow keys move a highlighted triangle and Enter paints it. Arrow keys nudge a part when paint mode is off.
- Slice with the bundled engine and read time, filament use, and a layer of the toolpath.
- Choose a machine from the OrcaSlicer vendor library. The plate size comes from that machine's nozzle preset.
- Discover a Bambu printer on the LAN, sign in to Bambu Cloud, send a sliced file, and pause, resume, or stop. The chamber camera can show stills or a live view when ffmpeg is installed.
- Cloud sign-in, the camera, and AMS slots appear only when the active printer connector supports them.

![Printers](docs/images/printers.png)

![Advanced settings](docs/images/advanced.png)

## Download

Alpha builds are attached to the GitHub release for that version. The title is `MySlicer x.y.z (alpha)`.

| System | File | Install |
| --- | --- | --- |
| macOS 12 or newer, Apple silicon | `MySlicer_x.y.z_aarch64.dmg` | Open the disk image and drag MySlicer to Applications. |
| Windows 10 or newer, 64-bit | `MySlicer_x.y.z_x64-setup.exe` | Run the installer. |

The builds are unsigned until the signing secrets in [docs/development.md](docs/development.md) are set.

On macOS, Gatekeeper says the app is from an unidentified developer. Open System Settings, Privacy & Security, and choose Open Anyway, or right-click the app and choose Open.

On Windows, SmartScreen may say the publisher is unknown. Choose More info, then Run anyway.

The app includes the OrcaSlicer engine. The first launch does not download a separate slicer.

## Build from source

macOS, Windows, and Linux commands are in [docs/development.md](docs/development.md).

```text
git clone --recurse-submodules https://github.com/noviceiii/myslicer.git
cd myslicer
npm ci
npm test
npm run build:engine
npm run dev
```

`npm run build:engine` compiles OrcaSlicer. That step is long the first time. `npm run dev` opens the window. `npm run build` writes the installer for the system you are on, with the engine copied into the app.

## Architecture

Rust owns files, slicing, and printers. The window is Tauri and React. Printer vendors implement one connector interface. Bambu Lab is the implementation shipped today. Moonraker, OctoPrint, and PrusaLink are not implemented. The extension point is described in [docs/architecture.md](docs/architecture.md).

## Known limitations

- No printer was on the network used to test sending a job. LAN commands match the published Bambu protocol and pass against local stand-ins.
- The chamber camera assumes RTSPS on port 322, which is the enclosed-printer port. A different port fails with an error on screen.
- Orbiting the plate uses the pointer. Arrow keys move or paint. They do not orbit.
- Release builds are unsigned until the Apple and Windows certificates are added as repository secrets.
- Linux can compile the shell. The installers published here are macOS and Windows.

## License

[AGPL-3.0](LICENSE). The bundled OrcaSlicer engine is AGPL-3.0 as well. Corresponding source is this repository plus the pinned submodule `third_party/OrcaSlicer`. Third-party libraries are listed in [THIRD_PARTY.md](THIRD_PARTY.md).
