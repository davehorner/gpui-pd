# pd-runtime

UI-independent Pure Data documents, live editing, meters, and optional native or
browser playback. Hosts own audio devices, playback clocks, and song catalogs.
This crate has no GPUI or e_midi dependency and embeds no application songs.

Source: [davehorner/gpui-pd](https://github.com/davehorner/gpui-pd).
This source release is `0.1.4`. Rust 1.100
is the tested minimum toolchain. Start with this crate for a custom audio host;
use `gpui-pd` when you also need the editor.

```toml
[dependencies]
pd-runtime = { version = "0.1.4", features = ["native"] }
```

Use this workspace or a local path dependency when developing the runtime itself.

Version 0.1.4 improves live editing, abstraction companion resolution and engine
compatibility. Assistant UI and offline tour playback live in the gpui-pd crate;
this runtime remains independent of GPUI and model services.

## Features

| Feature | Purpose |
| --- | --- |
| Default (empty) | Patch parsing, serialization, selection, live documents, and VU calibration |
| `ext-else` | Opt-in curated permissive ELSE classes for native tutorial hosts; see [compatibility](../../docs/ext-else.md) |
| `native` | Compile the pinned Pd C engine and expose `native::Engine` |
| `web` | Browser integration feature; audio runs in the separate Emscripten engine |
| `web-assets` | Expose embedded `web_assets::FILES` and the `web_assets::stage` library function |

`model::Patch` represents nested canvases, arrays, widgets, and connections.
`live::LiveDocument` supplies stable runtime IDs for incremental edits. Unchanged
objects retain their state across movement, rewiring, and edits to other objects.
Replacing an object's creation text recreates that object. Unsupported document
records return an error rather than silently replacing the document.

## Native tutorial runtime (unreleased)

Use `native,ext-else` together for the curated ELSE engine. This feature is
forwarded to `pd-engine-sys`; it does not embed tutorial lessons or create a UI.
The separate tutorial JavaScript app supplies repository lesson/companion bytes
to gpui-pd's shell binding. Default builds stay vanilla Pd.

This runtime owns legacy text decoding, template/scalar preservation, escaped
space handling in generated array names, and live GOP/array snapshots. GOP
snapshots follow dynamic display labels, geometry and colors, suppress unchanged
results, and expose actual instantiated controls to the host. `Engine::dsp_active`
reports changes made by a patch's DSP controls; `set_dsp` lets a host resume DSP.
Rendering, keyboard gestures, meters and audio-device output belong to gpui-pd
or another host.

```sh
cargo test -p pd-runtime --features native,ext-else --lib --test ext_else
```

Validation passed 43 runtime tests and eleven ELSE integration tests. The earlier 78
Part 1 fixture patches passed isolated load/render/GOP/array checks. The current
repository has 89 patches; 87 report no Pd errors and no ELSE object dependencies
remain missing. Interactive
desktop shell checks covered keyboard/display, gain/mute/DSP, waveforms/meters,
and GIF rendering. Browser/Android ELSE support is not yet validated. The
intentional DSP loop remains an exception. `[pd~]` now has an embedded child-instance adapter;
advanced custom GUI/data-structure parity is incomplete. See the workspace's
`docs/ext-else.md` for the complete source/license boundary and checker commands.

## Native audio

Enable `native` and use the owned engine instead of calling raw Pd FFI:

```rust,no_run
use pd_runtime::native::Engine;

let mut engine = Engine::new(48_000)?;
engine.note(60, 100, 0.5, 0, 0);
let stereo_frames = engine.render_block(); // [[f32; 2]; 64]
# Ok::<(), String>(())
```

`Engine::new` loads the bundled MIDI instrument patch. `open_patch` and
`load_assets` load host patches; `editor_load` and `editor_sync` apply editor
documents. The wrapper serializes Pd calls, selects the correct instance, and
cleans up its files and instance on drop. It does not start an audio device or
schedule the host's transport. Native initialization accepts 8–192 kHz.

Android hosts use `Engine::new_in(sample_rate, app_private_directory)`.
`open_patch(path)` resolves relative abstractions and samples beside that patch.
`load_assets(entry, files)` accepts relative filenames and arbitrary bytes,
preserving subfolders. Keep companion files beside their `.pd` source or at
the relative paths it references. Hosts can read them from disk, fetch them, or
embed them; embedding into e_midi is not required by this crate.

```rust,no_run
use pd_runtime::native::Engine;
let mut engine = Engine::new(48_000)?;
engine.open_patch(std::path::Path::new("puredata/my-song.pd"))?;
// The host sends render_block() frames to its own audio device.
# Ok::<(), String>(())
```
On Android API 26–27, `[file glob]` reports an unsupported operation; API 28+
uses Bionic glob. The engine registers upstream `bob~` and `lrshift~`.

## Browser audio and assets

`web/player.js` accepts the host's AudioContext, output node, and audio-clock
note timestamps. `web/midi-worklet.js` runs the pinned Pd WASM engine. Song
loading is serialized and validates the embedded catalog's build hash before
reporting readiness. Hosts pass a catalog with `assetHash`, `songs`, and
`files` to `loadSong(id, hash, catalog)`. Each file has a relative `name` and
either UTF-8 `text` or binary `bytes` (`Uint8Array`); patches are posted directly to the
AudioWorklet. Song files are never fetched by this player. Cancellation and
release tails are handled in the worklet.

The host may fetch external patches and companions before calling `loadSong`;
the same API accepts embedded content. Relative directories are retained.
Autonomous patches can opt into transport control with `autonomous: true` and
`transport(at, position, running, reset, rate)`, using AudioContext seconds.
Late starts replay DSP silently with bounded catch-up. Hosts still own clock
estimation and transport; unseeded randomness or external input can differ.

Standalone hosts can stage runtime files from their build script:

```rust,no_run
pd_runtime::web_assets::stage("static/pd-runtime")?;
# Ok::<(), std::io::Error>(())
```

Serve `.wasm` as `application/wasm` over HTTPS or localhost. No npm or application
server is needed. The Rust WASM module does not link the C engine directly:
browser hosts load the separately compiled Emscripten module.

Song data belongs to the host. e_midi embeds its five Pd arrangements directly
behind its optional `pd` feature. Hosts enable e_midi's `pd-web-assets` feature
and use `e_midi::pd::web_assets()` to serve the shared engine/runtime bytes, or
`e_midi::pd::write_web_assets(destination)` to stage those runtime files.
e_midi passes its embedded songs directly to JavaScript and the AudioWorklet;
hosts do not stage song folders or a song manifest.
It owns synchronized starts, groups, late joining, and drift control.
There is no separate song-content crate.
There is no runtime asset binary to build or run.

## Validation

From the gpui-pd source workspace:

```sh
cargo test -p pd-runtime --features native -- --test-threads=1
node scripts/test-pd-runtime.mjs
node scripts/test-live-engine.mjs
node scripts/test-trigger-engine.mjs
node scripts/test-pd-output-meter.mjs
```

These exercise real Pd PCM, instance isolation, live edits, nested canvases,
arrays, widget feedback, clipboard transforms, message ordering, deadline
scheduling, cancellation, and calibrated stereo meters. Node runs the tests
without npm packages; the generated engine assets must already exist.

## Licensing and release status

The Rust layer is MIT-licensed. The optional `ext-else` native engine also
includes WTFPL ELSE sources and MIT compatibility code supplied by
`pd-engine-sys`; GPL-derived implementations are excluded. Retain that crate's
ELSE and compatibility notices when distributing the extended engine. Tutorial
content has its own CC BY-NC-ND 4.0 license and remains in the separate tutorial repository.

The bundled engine retains upstream BSD notices
in `LICENSE-PD.txt`; the FFT attribution is in `LICENSE-FFT.txt`. Both notices
are included by the browser asset staging API. Native sources come from
`pd-engine-sys`, which retains the source-level notices.
Publication is restricted to crates.io. Metadata and package validation are
tracked in the repository's `RELEASING.md`.
These instructions describe the local source integration.

Live abstraction views expose the existing canvas through `editor_view`. `LiveDocument::scoped` applies structural edits to that canvas through `editor_sync`, preserving its parent connections, sibling instances, and unchanged object state. Runtime snapshots include nested inline subpatches and array data. Hosts must keep the scope owner and stable node IDs returned by the runtime.

## Optional external libraries

`ext-else` enables the curated ELSE selection.
`ext-cyclone` enables the 50-class Cyclone selection and upstream DSP-toggle abstraction. Both are opt-in
and may be combined; neither changes default vanilla builds. Use explicit
`cyclone/` names to avoid collisions. The current external-library integration
is native; the separate WASM engine is not yet extended.

See [Cyclone support](../../docs/ext-cyclone.md) for classes, source pins, licensing and tests.

`pd~` runs a child patch in an isolated libpd instance with 64-frame synchronous
audio, receiver messages, stdout, and Start/Stop. It shares the compiled engine;
it does not provide process isolation or asynchronous FIFO latency. Native and
optimized WASM tests cover stereo routing and restart. Android device testing
and browser ELSE-wrapper validation remain outstanding.

Optional `media-gstreamer` enables native GStreamer decoding for `else/player~`.
Pd owns the playback clock, arrays, audio output and meters. It requires the
native SDK/plugins and is excluded from default builds. See the workspace `docs/media-gstreamer.md` for setup, tests and platform limits.
