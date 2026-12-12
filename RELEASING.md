# Pd 0.1.2 release

Publish `pd-engine-sys`, `pd-runtime`, then `gpui-pd`, all at 0.1.2, from a reviewed commit in https://github.com/davehorner/gpui-pd. The previously published Pd release is 0.1.1. Rust 1.100 is the validated toolchain.

## Ownership and consumers

Core gpui-pd owns the editor and upstream examples. e_midi owns and embeds its MIDI and Pure Data songs and companion files. e_midi 0.4.0 already allows pd-runtime 0.1.2 through its dependency range and needs no new release for this update. Update Visible Dave's minimum gpui-pd version and Cargo.lock to consume published 0.1.2 without development overrides.

The JavaScript extension is host-provided: `[js name]` receives bangs and gpui-pd executes the matching `[text define -k name]` buffer outside the audio callback. Click the object to edit its named text buffer. Native execution uses QuickJS; include its notice in distributions.

## Preflight

```powershell
python scripts/package-library.py
python scripts/release-preflight.py --publishing
# Optionally verify a separate e_midi checkout:
python scripts/release-preflight.py --publishing --emidi vendor/emidi-upstream/e_midi
python scripts/verify-pd-packages.py
cargo test --offline --features native-host --lib
node scripts/test-engine.mjs
node scripts/test-editor-demo-waveforms.mjs
node scripts/test-gop-engine.mjs
node scripts/test-script-schedule.mjs
node scripts/test-console-example.mjs
node --test scripts/test-editor-host.mjs
```

The isolated package smoke copies Cargo-listed files and builds the crates with local sibling paths for unpublished dependencies. It does not substitute for registry-backed `cargo publish --dry-run` verification. Do not publish a dirty snapshot. Package lists must exclude consumer checkouts, build output, DICOM assets, and e_midi's songs. Preserve upstream Pd, FFT, GPUI Kit, fonts and QuickJS notices.

## Ordered upload

After committing and pushing the reviewed source, inspect each archive and run:

```powershell
cargo publish -p pd-engine-sys --dry-run
cargo publish -p pd-engine-sys
# Wait until crates.io resolves 0.1.2 before verifying the next crate.
cargo publish -p pd-runtime --dry-run
cargo publish -p pd-runtime
cargo publish -p gpui-pd --dry-run
cargo publish -p gpui-pd
```

Tag the same source commit `v0.1.2` and publish release notes describing the editor/runtime changes. Pushing main runs `.github/workflows/pages.yml`, which builds and validates the optimized standalone site and deploys Pages. Verify the final deployment and its WASM/engine assets.

## Visible Dave

Update its registry gpui-pd requirements to 0.1.2 and regenerate Cargo.lock. Keep e_midi at 0.4.0 and ensure only the intended pd-runtime version is resolved. Run desktop, WASM, and Android checks without `--config` development patches. The Android build script must configure libclang and the NDK bindgen sysroot for native QuickJS.

Commit the consumer changes to the Visible Dave repository, including Android system-bar, safe-area, input and floating-monitor fixes. Do not add DICOM data. Tag v0.8.3 to run its signed APK/EXE/DMG workflow; deploy its web build through the Pages workflow. Monitor the workflows until completion and inspect their released artifacts.

Windows, Android ARM64 and WASM have local runtime/device checks. macOS and Linux validation depends on their CI results; do not describe unexecuted checks as passing.
