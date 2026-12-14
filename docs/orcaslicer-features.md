# OrcaSlicer feature inventory

Source: OrcaSlicer 2.5.3 (`40c05129f566f3aef354ef4f9a6b3761fc678365`) and the wiki table of contents at <https://www.orcaslicer.com/wiki> as fetched on 14 December 2026. Names below are the wiki's own groups. Nothing here is added because it "sounds like a slicer feature."

Status: **done** means MySlicer 0.1.6 exposes it. **planned** means the bundled engine can do it and MySlicer does not show it yet. **out of scope** means it does not belong in this X2D app.

## Prepare

| Feature | Status | How MySlicer presents it |
| --- | --- | --- |
| Add objects (STL, 3MF, STEP) | done | Import, plus a 20 mm cube. STEP is tessellated with OpenCascade (`occt-import-js` 0.0.23) in the window, then stored as a mesh. |
| Add plate | done | Plate tabs. Slice uses the active plate only, so a second plate cannot silently join the first. |
| Auto orient | done | Lay flat. One button, named for the result. |
| Auto arrange | done | Arrange. Parts that do not fit are named. |
| Move, rotate, scale | done | Drag for X/Y. Numeric fields for position and rotation. Scale stays positive so mirror is not an accidental negative number. |
| Lay on face | planned | Lay flat uses the bounding box, not a clicked face. |
| Split to objects / parts, instances | planned | One mesh per imported object. |
| Variable layer height | done | Z bands on the selected object. They are written to `Metadata/Slic3r_PE_layer_heights_profile.txt` in the 3MF the engine slices. |
| Cut and Boolean | done | Cut keeps both sides. Boolean is union, subtract, or intersect through Manifold. An open mesh is closed by filling boundary loops before the boolean, then repaired with Manifold's robust import if it is still not a solid. |
| Measure | done | Reports size, volume, and triangle count for the selection. |
| Emboss | done | Raises Roboto outlines, extruded by Manifold, on the top of the selection. |
| Simplify / fix model | planned | The engine repairs on slice. There is no separate fix button. |
| Support and seam painting | done | Click faces in the viewport. Support paint is stored as Orca's `slic3rpe:custom_supports` nibbles (`4` enforcer, `8` blocker). Seam uses `slic3rpe:custom_seam`. |
| Fuzzy-skin and color painting | done | Fuzzy paint is `slic3rpe:fuzzy_skin`. Color paint is `slic3rpe:mmu_segmentation` for filament 1 or 2. Painting fuzzy switches the style to painted only. |
| Brim-ear painting | done | Click, or move the paint cursor and press Enter. Points are stored as Orca mouse ears (`Metadata/brim_ear_points.txt`) and the brim type switches to mouse ears. |
| Assemble / assembly view | planned | |
| Emboss, SVG, image, texture displacement | out of scope | These are modeling tools. The X2D workflow starts from a mesh. |

## Quality

| Feature | Status | How MySlicer presents it |
| --- | --- | --- |
| Layer height, first layer height, line width | done | Layer height is basic. The other two are behind Show advanced. |
| Seam position | done | Advanced, with aligned as the default so the seam is predictable. |
| Walls and surfaces, wall loops | done | Wall count is basic. |
| Precision, ironing, Z contouring, wall generator, bridging, overhang quality | planned | Passed through only when an Orca preset already contains them. |
| Precise wall, polyholes, sandwich wall order, scarf seam | planned | Named in the OrcaSlicer 2.5.3 readme. Not separate MySlicer rows yet. |
| Elephant foot compensation | done | Advanced. The Orca key is `elefant_foot_compensation`. |

## Strength

| Feature | Status | How MySlicer presents it |
| --- | --- | --- |
| Walls | done | Same control as quality wall count. |
| Top and bottom shells | done | Advanced. |
| Sparse infill density | done | Basic, labeled "Infill", default 15%. |
| Infill pattern, including gyroid | done | Advanced. Gyroid is the default. |
| Infill rotation template language | planned | A profile feature, not a daily control. |

## Speed and cooling

| Feature | Status | How MySlicer presents it |
| --- | --- | --- |
| Outer wall, inner wall, infill, and travel speed | done | Advanced. Defaults are below the X2D's maximum so the first print is not at 1000 mm/s. |
| Initial layer speed, overhang speed, acceleration, jerk | planned | |
| Volumetric speed mode | out of scope for 2.5.3 | The wiki marks it as a nightly-only feature, so the pinned 2.5.3 engine does not treat it as stable. |
| Filament cooling | planned | |

## Support

| Feature | Status | How MySlicer presents it |
| --- | --- | --- |
| Enable supports | done | Basic, off by default. |
| Type `tree(auto)`, `tree(manual)`, `normal(auto)`, and `normal(manual)` | done | Painting support switches an automatic style to the painted one. |
| Threshold angle | done | Basic. |
| Support on build plate only | done | Advanced. |
| Critical regions only | done | Advanced. Wiki variable `support_critical_regions_only`. |
| Raft, support filament, support ironing, tree style details | planned | |

## Adhesion and other process

| Feature | Status | How MySlicer presents it |
| --- | --- | --- |
| Brim type and width | done | Auto brim is basic. Width is advanced. |
| Skirt loops and distance | done | Advanced. |
| Fuzzy skin, special mode, G-code output, post-processing scripts | planned | A post-processing script can change G-code after a review. It stays out of the basic column. |

## Material

| Feature | Status | How MySlicer presents it |
| --- | --- | --- |
| Presets PLA, PETG, ABS, ASA, TPU | done | Chosen by name. Temperatures stay inside the X2D limits. |
| Nozzle and bed temperature, including first layer | done | Nozzle and bed are basic. First layer is advanced. |
| Flow ratio, retraction length and speed | done | Advanced. |
| Adaptive pressure advance | done | Advanced filament settings: the switch, the measurement triplets, and the within-feature switch. The chamber limit stays on the printer profile. |
| Filament inventory and color | done | A separate Filament page, not mixed into the process list. |

## Multimaterial and AMS

| Feature | Status | How MySlicer presents it |
| --- | --- | --- |
| AMS slot mapping | done | Four slots per saved printer, each a spool dropdown. |
| LAN `ams_mapping` for up to four colors | done | Built as the documented 5-element array. A fifth color is an error. |
| Prime tower and flush multiplier | done | Basic wipe-tower switch and width. Flush multiplier is advanced and scales Orca's purge volumes. |
| Ooze prevention and filament by feature | done | Advanced. Ooze prevention, plus filament numbers for outer walls, inner walls, and sparse infill. 0 keeps the object's filament. |
| IDEX/IQEX parallel printing | out of scope | The X2D is not an IDEX printer. The 2.5.3 readme describes this for IDEX machines. |

## Preview

| Feature | Status | How MySlicer presents it |
| --- | --- | --- |
| Slice time and filament weight | done | Taken from `slice_info.config` after the engine exits. |
| Layer toolpath list | done | One layer at a time. Relative G-code is rejected instead of drawn wrong. |
| Color G-code preview, travel view, slider scrubbing of the full toolpath | planned | The list is a stand-in, not the engine's 3D preview. |

## Device and monitor

| Feature | Status | How MySlicer presents it |
| --- | --- | --- |
| LAN discovery | done | SSDP on UDP 2021, with a distinct error if the port is busy. |
| Cloud login, email code, authenticator code | done | Password is not stored. The authenticator challenge uses the documented tfa login path. |
| Status, pause, resume, stop, send file | done | One printer page. Send uses LAN FTPS, and says so if you only have a cloud entry. |
| Camera stills | done | Refreshing JPEG via ffmpeg. |
| Live decoded video | done | ffmpeg decodes the RTSPS stream to MJPEG and a local page serves it. The X2D port is still the enclosed-printer assumption (RTSPS 322). |
| Print-finished notification | done | System notification when the state becomes FINISH or FAILED while MySlicer is running. |
| Klipper, PrusaLink, OctoPrint | out of scope | Not Bambu printers. |
| Multiple printers at once | planned | |

## Profiles, calibration, and the rest

| Feature | Status | How MySlicer presents it |
| --- | --- | --- |
| Process, filament, and printer JSON passed to the CLI | done | `--load-settings` and `--load-filaments`. An optional Orca printer preset replaces the small X2D bed file. |
| User-visible setting search | done | One field. Advanced rows are hidden until the toggle or a search hit. |
| Calibration: temperature, flow, retraction, pressure advance, volumetric speed, cornering, input shaping, VFA, tolerance | done | Prepare inserts a printable mesh for each. Adaptive pressure advance is still not generated. |
| CLI mode | done | That is how slicing runs. The person does not see the flags. |
| Design tab | out of scope | Experimental CAD inside OrcaSlicer. |
| Plugins and speed dial | out of scope | A plugin store is a second product. |
| Publish 3MF | out of scope | A MakerWorld workflow, not a local print. |
| Belt printer | out of scope | The plate is the X2D volume. |
| Network printers other than Bambu | out of scope | |

The pinned engine is OrcaSlicer 2.5.3. Newer nightly-only options are not listed as done.
