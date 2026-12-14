# Development setup

The same workspace builds the Mac app and the Windows app. Commands below are `npm` and `cargo`. They work in Terminal and in PowerShell. Rust is pinned to 1.100.1 by `rust-toolchain.toml`. Node 20 or newer is required. This repo was developed against Node 22.

## macOS

1. Install Xcode Command Line Tools: `xcode-select --install`.
2. Install Rust: <https://rustup.rs>. Then `rustup show` should report 1.100.1 after you are inside this repo.
3. Install Node 22 from <https://nodejs.org> or from your version manager.
4. Install OpenSSL so the file-upload client can link:

   ```text
   brew install openssl@3 pkg-config
   ```

   Add this to your shell profile so later terminals can see it:

   ```text
   export PKG_CONFIG_PATH="$(brew --prefix openssl@3)/lib/pkgconfig"
   export OPENSSL_DIR="$(brew --prefix openssl@3)"
   ```

5. Fetch the engine and build it once. This compiles OrcaSlicer 2.5.3 from `third_party/OrcaSlicer`:

   ```text
   git submodule update --init --depth 1
   npm run build:engine
   ```

   The result is copied to `apps/desktop/src-tauri/engine`, which Git does not track. CI does this build and caches it.
6. Optional: `ffmpeg` on `PATH` for a chamber snapshot.

Then, in this repo:

```text
npm ci
npm test
npm run dev
```

`npm run dev` opens the window. `npm run build:engine` fills `apps/desktop/src-tauri/engine`, which Tauri copies into the app as a resource. `npm run build` then writes the `.dmg` and `.app` under `target/release/bundle` (the workspace target directory, not `src-tauri/target`). Run `node scripts/install-engine.mjs --into target/release/bundle` after that build so the Mac app keeps the engine's symlinks, then `node scripts/measure-bundle.mjs`. That script checks the engine is inside the bundle, records its size and a 20 second `--help` startup probe, and refreshes the disk image.

Apple Silicon is the CI target (`macos-latest`). An Intel Mac can build too. The release workflow does not cross-compile a universal binary.

A private repository's included Actions minutes are not enough for several full OrcaSlicer builds at once. When the budget is spent, jobs fail immediately with "an Actions budget is preventing further use." Raise the spending limit, then re-run the 0.1.5 CI and Release workflows. Each tag starts a second engine build on top of the pull-request bundle job.

### Sign and notarize a Mac build

The release workflow signs and notarizes when these repository secrets are set. The Apple Team ID is `8W6JSRN27F`. If the certificate secret is empty, the workflow uploads an unsigned bundle and does not fail.

| Secret | What to store |
| --- | --- |
| `APPLE_CERTIFICATE` | Base64 of the Developer ID Application `.p12` |
| `APPLE_CERTIFICATE_PASSWORD` | Password for that `.p12` |
| `APPLE_SIGNING_IDENTITY` | The identity string, for example `Developer ID Application: Your Name (8W6JSRN27F)` |
| `APPLE_TEAM_ID` | `8W6JSRN27F` |
| `APPLE_ID` | Apple ID email used by `notarytool` |
| `APPLE_PASSWORD` | App-specific password for that Apple ID |

To sign on your Mac instead:

1. `npm run build`.
2. `codesign --force --deep --options runtime --sign "Developer ID Application: Your Name (8W6JSRN27F)" "target/release/bundle/macos/MySlicer.app"`.
3. `ditto -c -k --keepParent MySlicer.app MySlicer.zip` from that bundle directory.
4. `xcrun notarytool submit MySlicer.zip --apple-id you@example.com --team-id 8W6JSRN27F --password APP_SPECIFIC_PASSWORD --wait`.
5. `xcrun stapler staple MySlicer.app`.

## Windows

1. Install Visual Studio Build Tools with the Desktop development with C++ workload.
2. Install Rust from <https://rustup.rs> with the `x86_64-pc-windows-msvc` toolchain. Opening this repo selects Rust 1.100.1.
3. Install Node 22.
4. Install WebView2 if it is not already present. Current Windows 11 installs include it.
5. OpenSSL is compiled from source on Windows by the `vendored` feature of the `openssl` crate. You do not need a separate OpenSSL install. The first build is slower because of that.
6. Build the engine with `npm run build:engine`. That runs `build_win.bat -ds` inside `third_party\OrcaSlicer` and copies the executable into `apps\desktop\src-tauri\engine`. GitHub's Windows runners already have CMake, Perl, and Git. The script's `-u` install stops the shell and does not continue into the build, so CI does not pass `-u`.

In PowerShell, from this repo:

```text
npm ci
npm test
npm run dev
```

`npm run build` writes an NSIS installer under `apps/desktop\src-tauri\target\release\bundle\nsis`.

### Sign a Windows build

The release workflow signs `.exe` and `.msi` files when these repository secrets are set. If `WINDOWS_CERTIFICATE` is empty, the upload stays unsigned.

| Secret | What to store |
| --- | --- |
| `WINDOWS_CERTIFICATE` | Base64 of the Authenticode `.pfx` |
| `WINDOWS_CERTIFICATE_PASSWORD` | Password for that `.pfx` |

To sign locally, install a current Windows SDK and run `signtool` with your Authenticode certificate:

```text
signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /f your-cert.pfx /p YOUR_PASSWORD MySlicer_0.1.2_x64-setup.exe
```

Use your certificate vendor's timestamp URL if it is not DigiCert.

## Tests and lint

```text
npm test
npm run lint
```

`npm test` is `cargo test --workspace` plus Vitest. `npm run lint` is Clippy with warnings denied, plus Biome. On Linux, `cargo test --workspace` also compiles the Tauri shell and needs WebKitGTK 4.1, `libayatana-appindicator3-dev`, `librsvg2-dev`, `patchelf`, and `libssl-dev`.

## Line endings

`.gitattributes` stores text as LF. Leave Git's `core.autocrlf` off, or set it to `input`, so Windows checkouts do not rewrite Rust and TypeScript files.
