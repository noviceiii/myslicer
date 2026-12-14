# Paint, emboss, and keyboard access

Date: 14 December 2026. Subject: MySlicer 0.1.4 outline emboss, mesh repair, adaptive pressure advance, brim ears, and keyboard painting.

## Walkthrough

| Use case | What the person does | Result |
| --- | --- | --- |
| Emboss | Type text and a depth, then Emboss on top. | Roboto outlines are extruded and united with the part. A missing glyph is an error. The field allows 32 characters. |
| Boolean on an open mesh | Union or subtract a part that is missing a face. | Boundary loops are filled, then Manifold imports the solid. A cube missing its top still has the closed volume. |
| Adaptive pressure advance | Show advanced, Filament page or the prepare filament group. | The switch is off by default. The measurement box takes triplets such as `0.04,3.96,3000`. |
| Brim ear | Choose Brim ear, set the radius, click the model or press Enter on the highlighted triangle. | The brim type becomes mouse ears. The point is stored in the mesh coordinates Orca reads from `Metadata/brim_ear_points.txt`. |
| Keyboard painting | Focus the plate, turn on a paint tool, press the arrow keys, then Enter. | The highlighted triangle turns yellow. Enter paints it. Arrow keys nudge only when no paint tool is on, so the two uses do not fight. |

## Fixes in this pass

- Paint tools name the keyboard path in the inspector.
- The brim-ear radius field has an accessible name.
- Emboss no longer uses a 3×5 bitmap.

Orbit is still a pointer gesture. A person who can use the keyboard can place, rotate, and paint triangles. They cannot orbit the camera from the keyboard.
