# MySlicer

MySlicer 0.1.4 is a desktop slicer for the Bambu Lab X2D. It is free software under [AGPL-3.0](LICENSE). The slicing engine is [OrcaSlicer](https://github.com/OrcaSlicer/OrcaSlicer) 2.5.3, built from the pinned submodule and shipped inside the app.

Everyday settings stay on the prepare column. The rest open with one toggle, or with setting search.

![Prepare](docs/images/prepare.png)

## What you can do

- Import STL or 3MF, add plates, move, lay flat, arrange, undo, and save a project.
- Slice with the bundled engine and read time, filament use, and a layer of the toolpath.
- Keep filament spools and map them to AMS slots.
- Discover a printer, sign in to Bambu Cloud (password, email code, or authenticator code), watch the job, pause, resume, stop, and see the chamber camera as refreshed stills.

## Build

Mac, Windows, and the commands are in [docs/development.md](docs/development.md).

```text
git submodule update --init --depth 1
npm ci
npm test
npm run build:engine
npm run dev
```

`npm run build:engine` is the long C++ build. CI caches it. `npm run dev` opens the window. `npm run build` makes the installer for the system you are on.

## Docs

- [Gaps still open](docs/gap-list.md)
- [OrcaSlicer feature inventory](docs/orcaslicer-features.md)
- [Requirements](docs/requirements.md)
- [Architecture](docs/architecture.md)
- [Contributing](CONTRIBUTING.md)
- [Security](SECURITY.md)
- [Code of conduct](CODE_OF_CONDUCT.md)
