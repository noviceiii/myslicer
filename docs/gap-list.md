# Gap list

Compared with Bambu Studio and with the OrcaSlicer 2.5.3 wiki. Status is updated as work lands. Priority is what a person printing on an X2D hits first.

| ID | Gap | Priority | Status |
| --- | --- | --- | --- |
| G1 | Slicer only if OrcaSlicer is installed separately | P0 | Done in 0.1.1. The app looks for a bundled OrcaSlicer 2.5.3 build first. 0.1.5 copies that engine into `MySlicer.app` (and into the Windows installer via Tauri resources) and fails the bundle job if the binary or the installer is missing. |
| G2 | One build plate | P0 | Done in 0.1.1. Projects have named plates. Slice sends only the active plate. |
| G3 | No job-finished notification | P0 | Done in 0.1.1 while MySlicer is running, including when the window is unfocused. A quit app cannot watch the printer. |
| G4 | Camera is one manual snapshot | P1 | Done in 0.1.1 as a refreshed still every 4 seconds. 0.1.2 adds a decoded MJPEG live view (G4b). |
| G5 | Cloud authenticator-app sign-in | P1 | Done in 0.1.1 via `POST /v1/user-service/user/tfa/login` with the `tfaKey` from the login response. |
| G6 | STEP import | P1 | Done in 0.1.2. The window tessellates STEP with OpenCascade (`occt-import-js` 0.0.23, LGPL-2.1) and stores the triangles. |
| G7 | Signed Mac and Windows releases | P1 | Prepared in 0.1.2. The release workflow signs when the secrets in `docs/development.md` are set. The Apple Team ID is `8W6JSRN27F`. The certificate files themselves are not in the repository. |
| G8 | Support and seam painting | P1 | Done in 0.1.2. Painted facets are written with Orca's `slic3rpe:custom_supports` and `slic3rpe:custom_seam` attributes. |
| G9 | Calibration generators (temperature, flow, pressure advance, retraction, volumetric speed) | P1 | Done. 0.1.2 added the first five meshes. 0.1.3 adds cornering, input shaping, VFA, and tolerance. |
| G10 | Variable layer height, cut, Boolean, emboss, measure | P2 | Done in 0.1.3. Layer-height bands, a plane cut, Manifold booleans (including non-convex), embossed text, and a measure readout. 0.1.4 embosses Roboto outlines and fills open meshes before the boolean. |
| G11 | Ironing, fuzzy skin, scarf seam, precise wall, bridging controls as their own rows | P2 | Partial. Seam position, walls, and support-critical-regions are in the catalog. The rest stay inside the Orca preset until a verified key is added. |
| G12 | Wipe tower, flush volumes, and per-feature filament | P2 | Done in 0.1.3 for the wipe tower, flush multiplier, ooze prevention, and outer-wall, inner-wall, and infill filament numbers. |
| G13 | Multi-device farm view and print queue | P2 | Open. One connected printer at a time. |
| G14 | Design tab (parametric CAD) | P3 | Out of scope. It is an experimental CAD modeler inside OrcaSlicer, not a slicing path. |
| G15 | Belt printers and IDEX/IQEX parallel copy | P3 | Out of scope. The product is the X2D. |
| G16 | Klipper, PrusaLink, and OctoPrint device pages | P3 | Not implemented. `PrinterConnector` is the extension point. Bambu Lab is the only connector. |
| G17 | MakerWorld publish and plugin store | P3 | Out of scope. Those are OrcaSlicer's services, not the X2D print path. |
| G18 | Keyboard-only 3D viewport | P2 | Done in 0.1.4. Arrow keys nudge, or move the paint cursor when a paint tool is on. Enter paints the highlighted triangle. Orbit stays on the pointer. |
| G4b | Decoded RTSP video | P2 | Done in 0.1.2 as MJPEG decoded by ffmpeg. The X2D camera port is still the enclosed-printer assumption (RTSPS 322). |

When a row changes, edit this file in the same commit.
