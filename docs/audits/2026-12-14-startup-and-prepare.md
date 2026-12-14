# Audit: startup, bundle, and the prepare screen

Date: 14 December 2026. Subject: MySlicer 0.1.1 UI, measured in headless Chrome against `vite preview` of the production bundle. The native Tauri process and a full OrcaSlicer engine build were not timed here. Those run on the macOS and Windows bundle jobs.

## Performance

| Check | Result |
| --- | --- |
| First load of the production page until the plate canvas exists | 2.7 s, including browser startup in the measurement script. A second navigation in the same browser was not separated out. |
| Viewport frame rate, empty X2D plate | 61 frames in one second. |
| Viewport frame rate with a large STL | Not measured. Import needs the desktop bridge, so this preview had no mesh. |
| JavaScript before opening the plate | 258 kB (80 kB gzip) for the shell, down from 820 kB when three.js was in the first file. |
| JavaScript for the plate view | 561 kB (139 kB gzip), loaded only when Prepare opens. |
| Slicing time | Not measured. It is the OrcaSlicer process. The app adds writing a 3MF and reading `slice_info.config`. |
| Engine binary size | Not measured until `npm run build:engine` finishes on a Mac or Windows runner. |

## What changed because of this

The shell used to ship three.js in the first 820 kB file. Prepare now loads that code on demand. The status chip no longer says "Slicer not found" before the check finishes, and it says "Engine bundled" when the copy inside the app is the one in use.

## Usability walkthrough

Nielsen heuristics, on the screens in `docs/images/`.

- **Prepare.** The rail, plate tab, and column match the task. Layer height, walls, and infill are visible. Show advanced reveals first-layer height, line width, and elephant foot without leaving the page. Empty-plate copy tells you to import or add a cube. Undo and Redo are in the status bar.
- **Status.** A banner explains that the browser preview cannot talk to a printer. That is accurate and easy to dismiss. The chip "Preview" replaces a false "not found" alarm in that mode.
- **Printers.** Name, address, serial, and access code are separate labeled fields. Discover, camera, and cloud are stacked instead of sharing the process list. The camera text says stills, and that ffmpeg is required, so it does not promise a video player.
- **Consistency.** The same four destinations exist on every screen. Shortcuts are listed in Help.
- **Errors.** Missing models, a plate with nothing on it, and a missing engine each have their own sentence.
- **Accessibility.** Controls are buttons and inputs with names. Focus rings are in the stylesheet. The 3D view is still pointer-first. That remains gap G18.
- **Recognition.** Plate 1 and Add plate are visible. Search is the Find button and Command-K.

No further UI change came out of the printers and advanced screenshots beyond the chip and the code split.
