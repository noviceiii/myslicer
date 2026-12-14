# Modeling tools

Date: 14 December 2026. Subject: MySlicer 0.1.3 emboss, measure, paint, calibration, and keyboard nudging.

## Walkthrough

| Use case | What the person does | Result |
| --- | --- | --- |
| Measure | Measure on the selected part. | A notice states size, volume, and triangle count. The button is in tab order. |
| Emboss | A labeled text field and a labeled depth, then Emboss on top. Letters and digits only. | The letters are united with the solid, so a later slice includes them. A character outside that set is an error. |
| Fuzzy and color paint | Fuzzy, Color 1, and Color 2 are pressed-state buttons next to support and seam. | Fuzzy paint turns the fuzzy-skin setting to painted only. Colors are stored as Orca filament indices 1 and 2. |
| Boolean | Union, Subtract, and Intersect. | Manifold accepts non-convex meshes. An empty result is an error. |
| Calibration | Cornering, input shaping, VFA, and tolerance sit with the earlier generators. | Each inserts a mesh that starts on the bed. |
| Keyboard viewport | Click the plate. Arrows nudge 1 mm, Shift nudges 10 mm, Page Up and Page Down change height, [ and ] rotate. | The plate view has an accessible name that says this. Keys do nothing while a paint tool is active, so painting is not also a move. |

## Fixes in this pass

- The plate view can take keyboard focus, and a sentence in the inspector says how.
- Emboss and measure fields have accessible names.
- Paint modes expose pressed state, including the new fuzzy and color tools.

Orbit and painting still need the pointer. A person who cannot use a pointer can place a part with the number fields and the keys above, and cannot paint a single triangle without a pointer.
