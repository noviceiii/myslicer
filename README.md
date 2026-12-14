# MySlicer

MySlicer is a desktop slicer for Bambu Lab printers, starting with the Bambu Lab X2D. Version 0.1.0 prepares a plate, slices it by running [OrcaSlicer](https://github.com/OrcaSlicer/OrcaSlicer) as a separate program, and can monitor a printer on the LAN.

The interface keeps everyday controls visible and puts the rest behind one advanced toggle, plus a setting search. The Mac build is the first fully working target. Windows uses the same code and the same CI job.

## What 0.1.0 does

- Import STL and 3MF, show them on the X2D plate, move, lay flat, seat on the bed, arrange, undo, and save a project.
- Slice with the installed OrcaSlicer and read time and filament use from the result.
- Discover printers on the LAN, save an access code in the system keychain, and pause, resume, stop, or send a sliced file.
- Sign in to Bambu Cloud (password, or the emailed code when Bambu asks for one) and list bound printers.
- Keep a filament shelf and map spools to AMS slots.

STEP files are not imported yet. See [docs/requirements.md](docs/requirements.md) for what is later.

## Build and run

Install the tools in [docs/development.md](docs/development.md), then:

```text
npm ci
npm test
npm run dev
```

`npm test` runs the Rust tests and the UI tests. `npm run dev` opens the desktop window. `npm run build` produces a Mac disk image or a Windows installer, depending on the machine.

OrcaSlicer is not bundled. Install it, or set its executable path in the app. The license boundary is explained in [THIRD_PARTY.md](THIRD_PARTY.md).

## Docs

- [Research](docs/research.md)
- [Use cases](docs/use-cases.md)
- [Requirements](docs/requirements.md)
- [Architecture](docs/architecture.md)
- [Development on macOS and Windows](docs/development.md)
- [Contributing](CONTRIBUTING.md)
- [Agent notes](AGENTS.md)
