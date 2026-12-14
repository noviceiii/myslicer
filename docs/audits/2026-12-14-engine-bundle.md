# Engine bundle

Date: 14 December 2026. Subject: MySlicer 0.1.5 app bundle with the integrated OrcaSlicer engine.

## What the Mac runner actually built

On commit `2e0b6a3` the macOS bundle job compiled OrcaSlicer and produced `MySlicer.app` (17.81 MiB) and a disk image (7.31 MiB). Those sizes are the shell app. The engine copy then wrote `OrcaSlicer.app` to `apps/desktop/src-tauri/target/release/bundle/engine`, which is not the workspace bundle at `target/release/bundle/macos/MySlicer.app`. The same miss happened on `a5a1d7f` and `5bd24fe`. Each of those jobs failed afterwards on `actions/upload-artifact` with "Artifact storage quota has been hit" while trying to upload 25,815 files. The engine was not inside the app, and the disk image was sealed before the copy.

0.1.5 copies the engine into `Contents/Resources/engine` (Tauri resources, then a symlink-preserving copy on macOS), rebuilds the disk image from that app, and fails the job unless the engine executable is at least 8 MB and the disk image or installer is at least 80 MB. The job uploads only `target/bundle-report.txt`. A full-tree artifact upload is what exhausted the quota, so that upload is no longer required for the job to pass.

## Sizes and startup

The integrated binary's byte size and the `--help` startup probe are printed by `node scripts/measure-bundle.mjs` as `target/bundle-report.txt` on the bundle runner. This note will record those figures when the 0.1.5 Mac and Windows bundle jobs finish. Until then the only measured app size is the 17.81 MiB shell above.

Windows bundles on 0.1.2 failed in minutes because `build_win.bat -u` installs tools and exits. Later Windows jobs compile with `-ds` and were still in the engine build when this note was written. They still use the old output path, so a green Windows result has to come from the 0.1.5 workflow.
