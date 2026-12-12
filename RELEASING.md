# Pd integration release

## Release versions and publication

Canonical repository: https://github.com/davehorner/gpui-pd.
The release versions are `pd-engine-sys 0.1.1`, `pd-runtime 0.1.1`, and
`gpui-pd 0.1.1`. All declare Rust 1.100, the toolchain used for validation.
Windows desktop, Android ARM64, and browser WASM have device/runtime checks;
Linux and macOS have not been verified in this release preparation.

Registry verification on 2026-12-11 confirms all three Pd crates at `0.1.0`
and `e_midi 0.3.0` are published and not yanked. These versions are immutable.
Subsequent source changes require new versions. Use e_midi's release-plz workflow
for its next release; do not republish `0.3.0`.

The three Pd manifests restrict publication to `crates-io`. Publishing is an
explicit release action, separate from preflight and package checks. Confirm
the canonical source is committed and reachable before uploading. Registry-backed
verification of dependent crates must wait for preceding dependencies to be
published. Cargo needs an authorized crates.io credential; a successful dry run
does not establish that the credential is accepted for uploading.

Canonical source is this workspace. Visible Dave and the local e_midi integration
consume versioned Pd registry dependencies. The old `vendor/pd` snapshot remains
as a development artifact and is no longer selected by their manifests or
standard build scripts. BLE support was subsequently published as e_midi `0.3.1`
through release-plz. Visible Dave now pins that registry version and the Windows
bluest fix at `ba8cdbc0d18a1db56fd02839667089b517898519`; its local e_midi
source override has been removed. Development overrides belong to consuming
workspaces. See the
[upstream change review](docs/upstream-changes.md) before preparing the next release.
e_midi embeds and owns the songs. Core gpui-pd contains only upstream examples;
Visible Dave injects e_midi's catalog into the component and supplies its browser
asset library. The retained catalog has MIDI plus Stage II versions of the three
ragtime songs, Salsa, Bachata and effects. Preset selects six entries.

## Validate

The 17 bundled upstream examples are exercised with real Pd PCM in
`cargo test --features native-host --lib` and `node scripts/test-library-engine.mjs`.
Native and WASM builds include upstream `bob~` and `lrshift~`. Editor document replacement closes the
previous canvas before running the new loadbang, preventing global table names
from resolving to the old patch during sample reload.

For device/output checks, launch a debug desktop `--pd` build with
`VISIBLE_DAVE_PD_TEST_DIR` set to an absolute workspace test directory, then run
`python scripts/test-native-upstream.py --directory <directory>`. For a debug APK,
run `python scripts/test-native-upstream.py --serial <adb-serial>`. These checks
cover the complete catalog, actual stereo RMS/peak, 25%/75% volume, volume while
muted, mute without stopping DSP, leaving/returning to Pd, and replay. The final
step stops audition. Android diagnostics use the existing debuggable-APK intent
gate; desktop file diagnostics require an explicit opt-in directory and a debug
Rust build.

For real browser AudioContext/AudioWorklet checks, run
`python scripts/prepare-upstream-browser-audit.py`, serve
`target/upstream-browser-audit`, then press **Run all examples**. This uses the
production editor audio host and worklet with Rust-generated documents and the
unchanged upstream asset bundle. It displays results and suspends audio afterward.

```powershell
python scripts/package-library.py
python scripts/package-emidi-pd.py
python scripts/release-preflight.py --registry --publishing
python scripts/verify-pd-packages.py
node --test scripts/test-editor-host.mjs
.\scripts\build-visible-desktop.ps1
.\scripts\build-visible-web.ps1
.\vendor\1-visible-dave\scripts\build-android.ps1 -CheckOnly
```

The isolated smoke test copies only Cargo's package file list and builds/tests
the three Pd crates without access to repository source paths. It substitutes sibling
paths for unpublished versions. It does not replace registry packaging verification.
The editor's asset-only build needs no GPUI desktop dependencies or npm.

`release-preflight.py` validates required metadata, publication configuration, exact Cargo
file lists, source sizes and hashes, and (with `--registry`) registry names and
the existing e_midi version. It writes `target/release-preflight.json`.
The core archives exclude Visible Dave, e_midi songs, build output and npm files.
Inspect the archives and their license notices before uploading.
The runtime export includes both the Pd BSD terms and the OOURA FFT notice;
the editor export also carries GPUI Kit and font notices.

The 2026-12-11 preparation passed a clean Cargo-file-only build/test of all
three crates, headless runtime/asset tests, a WASM target check, a Rustdoc build,
the native editor catalog test (all 17 upstream examples), and e_midi's
no-Pd tests. `cargo package` verified the `pd-engine-sys` archive; dependent
registry packaging remains part of the ordered publish sequence below.
The five e_midi songs were also exercised through assignment on desktop,
physical Android, and real-browser WASM. Their playback/control results are
in `target/assigned-pd-{desktop,android,wasm}-all.json`; they are not full-length
device playthroughs. Core crate archives do not contain those songs.

## Publish crates in dependency order

After setting the intended versions and limiting publication to crates.io, run each
package's `cargo publish --dry-run` and inspect its archive before its actual
publish. Publish `pd-engine-sys`, then `pd-runtime`, then `gpui-pd`.
The Pd song catalog ships inside e_midi; there is no separate samples crate.
Dependent registry dry runs require the preceding versions to be available;
the local smoke test covers the prepublication integration stage.

For the first crate, packaging can already be verified without uploading:

```powershell
cargo package -p pd-engine-sys --allow-dirty --offline
```

`--allow-dirty` is for preparation snapshots only. Final uploads must use the
reviewed source commit. Run `cargo publish -p NAME --dry-run`, inspect the archive,
then run the authorized upload. Wait for crates.io to resolve that
version before repeating for the next dependency. Local workspace path
dependencies retain matching registry versions and are normalized by Cargo in
the package; development overrides must not leak into consumer instructions.

Release e_midi next with its embedded Pd songs and versioned optional `pd-runtime`
dependency, using version `0.3.0`. Test e_midi both with and without `pd`. Replace Visible Dave's
e_midi override with that release and remove Pd overrides when using registry
versions; regenerate locks and test from a fresh checkout. The vendored snapshot
can remain for reproducible builds if desired.

## Deploy Visible Dave

The web build output is `vendor/1-visible-dave/dist/web`. Deploy the entire folder,
including immutable `builds/` snapshots, Pd runtime/editor assets and license
notices, to an HTTPS static host. Serve `.wasm` as `application/wasm`. No npm or
application server is required. For a subdirectory deployment, pass its path to
`scripts/build-visible-web.ps1 -PublicUrl '/1-visible-dave/'`.

Release web builds compile the main UI with Visible Dave's `web-release`
profile (size optimization, full LTO, one codegen unit, aborting panics), then
run Trunk's `wasm-opt -Oz` before asset hashing and integrity generation.
The reconstruction worker retains the speed-focused `release` profile.
Native release builds retain their existing profile as well. Trunk applies
these settings from `web/index.html`, including in the Pages workflow.

Routes are `?demo`, `?music`, and `?pd`. Query flags share the same `index.html`,
so they need no separate server routes. Pairing fragments remain intact during
view navigation. The updated Visible Dave Pages workflow stages its runtime,
editor assets from the installed `gpui-pd 0.1.0` registry exporter before building.
`scripts/stage-pd-editor.py` installs that asset-only binary into the viewer's
local target directory. Its Trunk pre-build hook uses
the application's build script and e_midi's `write_web_assets` library API to
stage only the shared runtime. Embedded songs are passed directly to the
AudioWorklet; the editor receives its embedded manifest and pack through the
host API. Neither `pd-runtime/songs/` nor `pd-songs/` is deployed. No runtime/song asset binary
is required.

Visible Dave exports the editor with `--shared-runtime ../../pd-runtime` so its
worklet and the music player use one deployed Pd WASM, loader and live editing
module. URLs are relative to the editor's `web/` directory and work beneath a
deployment prefix. Exporting `gpui-pd-assets <destination>` without this option
still produces a self-contained editor. Use a clean export directory when
changing modes. Verify the staged shared worklet with
`node scripts/test-pd-output-meter.mjs vendor/1-visible-dave/dist/web`.

Browser editor audition is separate from synchronized score playback and stops
when leaving the Pd tab. Live editor changes do not replace another participant's
engine or the e_midi instrument patch. Native audition uses the optional
`native-host` adapter and CPAL. Desktop uses native file dialogs; Android uses
the Storage Access Framework. Android imports individual documents, so sibling
abstractions require a host asset bundle or an accessible search path. No registry upload or site deployment is performed
by the validation commands above.
