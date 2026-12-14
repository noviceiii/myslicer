# Contributing

MySlicer is a desktop app. Changes should build on macOS and stay valid on Windows. The setup for both systems is in [docs/development.md](docs/development.md). This file is the short path.

## Before you open a pull request

1. Install the tools in [docs/development.md](docs/development.md).
2. Run `npm test`.
3. Run `npm run lint`.
4. If you changed the window, run `npm run dev` and click through the flow you changed: import or the 20 mm cube, move, undo, slice if OrcaSlicer is installed, and the printer form.

`npm test` and `npm run lint` use npm and cargo, so the same commands work in PowerShell and in a Mac terminal.

## Where code goes

- Shared behavior goes in `crates/myslicer-core`, `crates/myslicer-slicer`, or `crates/myslicer-bambu`.
- The window and Tauri commands stay in `apps/desktop`.
- A setting that is sent to OrcaSlicer is a row in `shared/settings-catalog.json`, with a real Orca key.
- Do not copy OrcaSlicer, Bambu Studio, or libslic3r source into this repo. Run OrcaSlicer as a separate program. See [THIRD_PARTY.md](THIRD_PARTY.md).

## Errors and tests

Return a sentence the user can act on. Do not ignore a failed read, a non-zero slicer exit, or a printer rejection.

Add a test next to the logic you change. Rust tests cover meshes, placement, the Orca command line, MQTT framing, FTP upload against a local server, and cloud response parsing. Vitest covers undo, setting search, transforms, and the preview-mesh header. The transform fixture in `shared/fixtures/transforms.json` is shared. If you change placement math, update both sides and the fixture.

## Versioning

The version in the workspace and in `apps/desktop/package.json` is `x.y.z`, currently `0.1.7`. Release tags are the same text with no `v` prefix. Pushing a tag such as `0.1.1` runs the release workflow. Read [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before participating.
