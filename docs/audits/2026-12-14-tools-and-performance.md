# Tools and viewport performance

Date: 14 December 2026. Subject: MySlicer 0.1.2 prepare tools, and the 3D viewport with a large mesh.

## What was measured

Headless Chrome on this Linux machine, SwiftShader (no GPU), 1280×800, the same camera, plate, and `MeshStandardMaterial` the viewport uses. Pixel ratio was capped at 1.5.

| Triangles | Frames per second over 2 seconds |
| --- | --- |
| 12 | 59 |
| 200,000 | 9.5 |

A 200,000-triangle mesh is a large STL. 9.5 fps is the software renderer, not a Mac GPU. The viewport now caps the pixel ratio at 1.5 so a high-density display does not multiply that fill cost.

Native startup time and the engine binary size still need a finished bundle. On commit `2e0b6a3` the Windows bundle failed in about four minutes: `build_win.bat -u` installs prerequisites and then exits, telling the shell to restart, so the slicer was never compiled. 0.1.3 drops `-u`. The macOS engine build on that commit was still compiling when this note was written.

## Usability

Walkthrough of the new prepare actions, using the same Nielsen checks as the 0.1.1 prepare audit.

| Use case | What the person does | Result |
| --- | --- | --- |
| Import STEP | File import accepts `.step` and `.stp`. The window tessellates with OpenCascade and places the mesh. A file OpenCascade cannot read shows that error. | The control is the existing Import button. The empty-plate sentence names STEP. |
| Paint support or a seam | Support, Block, and Seam are toggle buttons (`aria-pressed`). Move returns to dragging. Clear paint removes both. The face turns green, red, or blue. | Painting support switches an automatic style to the painted style, so the engine is not left on `tree(auto)` after the person painted. |
| Variable layer height | From, To, and Height fields are labeled. Add band lists the band and Remove deletes that one. | Heights are from the bed, and the sentence says so. |
| Cut | One height field and Cut at this height. Both pieces stay where they were. | A plane that misses the mesh is an error from the core, not an empty object. |
| Boolean | Union, Subtract, and Intersect name the other solid. The sentence says union and intersect replace both, and subtract keeps the tool. | A non-convex mesh is refused with a sentence that points at Cut. |
| Calibration | Temperature, flow, retraction, pressure advance, and volumetric are separate buttons under their own heading. | Each inserts a mesh that sits on the bed. The temperature tower name lists 190–230. |
| Wipe tower | The switch and width are in the Prime tower group. Flush multiplier stays behind Show advanced. | Defaults match Orca: tower off, width 60 mm, multiplier 0.3. |
| Live camera | Live view and Show stills are separate. The image has alt text. A failed stream says to check ffmpeg or use stills. | The access code stays in the ffmpeg argument, not in the page URL. |

Keyboard: every new control is a button or a labeled field. The viewport itself is still pointer-driven (gap G18). Paint mode does not have a key of its own; the buttons are in the tab order.

Grouping: cut, Boolean, paint, and layer bands sit on the selected object. Calibration is outside that section so a person can insert a test with nothing selected. Advanced process rows, including the flush multiplier, stay behind Show advanced or search.

## Fixes from this pass

- Pixel ratio is capped at 1.5.
- Band fields have accessible names.
- Paint modes expose pressed state.
- The empty plate tells the person STEP is accepted.
