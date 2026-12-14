# Gap list

Compared with Bambu Studio and with the OrcaSlicer 2.5.3 wiki. Status is updated as work lands. Priority is what a person printing on an X2D hits first.

| ID | Gap | Priority | Status |
| --- | --- | --- | --- |
| G1 | Slicer only if OrcaSlicer is installed separately | P0 | Done in 0.1.1. The app looks for a bundled OrcaSlicer 2.5.3 build first. CI builds that engine from the pinned submodule and copies it into the app. A developer machine without that build still gets a clear error. |
| G2 | One build plate | P0 | Done in 0.1.1. Projects have named plates. Slice sends only the active plate. |
| G3 | No job-finished notification | P0 | Done in 0.1.1 while MySlicer is running, including when the window is unfocused. A quit app cannot watch the printer. |
| G4 | Camera is one manual snapshot | P1 | Done in 0.1.1 as a refreshed still every 4 seconds. A decoded live video stream is still open (G4b). |
| G5 | Cloud authenticator-app sign-in | P1 | Done in 0.1.1 via `POST /v1/user-service/user/tfa/login` with the `tfaKey` from the login response. |
| G6 | STEP import | P1 | Open. 0.1.1 still asks for STL or 3MF. OpenCascade is LGPL and a large WASM payload, and it is not in this build. |
| G7 | Signed Mac and Windows releases | P1 | Open. The release workflow uploads unsigned bundles. Signing steps are in `docs/development.md`. Certificates are not in the repository. |
| G8 | Support and seam painting | P1 | Open. Automatic tree and normal supports are in the prepare column. Painting enforcers on the mesh is not. |
| G9 | Calibration generators (temperature, flow, pressure advance, retraction, volumetric speed) | P1 | Open. The engine has these tests. MySlicer does not generate the patterns yet. |
| G10 | Variable layer height, cut, Boolean, emboss, measure | P2 | Open. Move, rotate, lay flat, seat, and arrange are done. |
| G11 | Ironing, fuzzy skin, scarf seam, precise wall, bridging controls as their own rows | P2 | Partial. Seam position, walls, and support-critical-regions are in the catalog. The rest stay inside the Orca preset until a verified key is added. |
| G12 | Wipe tower, flush volumes, and per-feature filament | P2 | Open. AMS slot mapping and a 4-color `ams_mapping` command are done. The X2D can hold more slots than that command. |
| G13 | Multi-device farm view and print queue | P2 | Open. One connected printer at a time. |
| G14 | Design tab (parametric CAD) | P3 | Out of scope. It is an experimental CAD modeler inside OrcaSlicer, not a slicing path. |
| G15 | Belt printers and IDEX/IQEX parallel copy | P3 | Out of scope. The product is the X2D. |
| G16 | Klipper, PrusaLink, and OctoPrint device pages | P3 | Out of scope. The device page speaks Bambu LAN and cloud. |
| G17 | MakerWorld publish and plugin store | P3 | Out of scope. Those are OrcaSlicer's services, not the X2D print path. |
| G18 | Keyboard-only 3D viewport | P2 | Open. Fields and shortcuts cover placement. The viewport itself is pointer-driven. |
| G4b | Decoded RTSP video | P2 | Open. The X2D camera port is still the enclosed-printer assumption (RTSPS 322). |

When a row changes, edit this file in the same commit.
