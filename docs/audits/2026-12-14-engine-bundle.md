# Engine bundle

Date: 14 December 2026. Subject: MySlicer 0.1.5 app bundle with the integrated OrcaSlicer engine.

## What the Mac runner actually built

On commit `2e0b6a3` the macOS bundle job compiled OrcaSlicer and produced `MySlicer.app` (17.81 MiB) and a disk image (7.31 MiB). Those sizes are the shell app. The engine copy then wrote `OrcaSlicer.app` to `apps/desktop/src-tauri/target/release/bundle/engine`, which is not the workspace bundle at `target/release/bundle/macos/MySlicer.app`. The same miss happened on `a5a1d7f` and `5bd24fe`. Each of those jobs failed afterwards on `actions/upload-artifact` with "Artifact storage quota has been hit" while trying to upload 25,815 files. The engine was not inside the app, and the disk image was sealed before the copy.

0.1.5 copies the engine into `Contents/Resources/engine` (Tauri resources, then a symlink-preserving copy on macOS), rebuilds the disk image from that app, and fails the job unless the engine executable is at least 8 MB and the disk image or installer is at least 80 MB. The job uploads only `target/bundle-report.txt`. A full-tree artifact upload is what exhausted the quota, so that upload is no longer required for the job to pass.

## Sizes and startup

The integrated binary's byte size and the `--help` startup probe are printed by `node scripts/measure-bundle.mjs` as `target/bundle-report.txt`. Those figures are not recorded yet. The 0.1.5 CI run `49347644606` and release run `49347635957` failed in a few seconds with no steps: "The job was not started because an Actions budget is preventing further use." The repository is private, and the earlier Mac and Windows engine builds had already used the included minutes. Raising the Actions spending limit, then re-running those two workflows, is what produces the report.

Until then the only measured app size is the 17.81 MiB shell above.

Windows bundles on 0.1.2 failed in minutes because `build_win.bat -u` installs tools and exits. The 0.1.3 Windows bundle (run `49310235073`) got past that and was still installing OpenCascade headers after two and a half hours. That job uses the old output path, so it cannot put the engine inside the installer. A green Windows result has to come from the 0.1.5 workflow after the budget is raised.
