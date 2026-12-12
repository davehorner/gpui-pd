# pd-runtime

UI-independent Pure Data documents, live editing, meters, and optional native or
browser playback. Hosts own audio devices, playback clocks, and song catalogs.
This crate has no GPUI or e_midi dependency and embeds no application songs.

Source: [davehorner/gpui-pd](https://github.com/davehorner/gpui-pd).
The current release is `0.1.2`. Rust 1.100
is the tested minimum toolchain. Start with this crate for a custom audio host;
use `gpui-pd` when you also need the editor.

```toml
[dependencies]
pd-runtime = { version = "0.1.2", features = ["native"] }
```

Use this workspace or a local path dependency when developing the runtime itself.

## Features

| Feature | Purpose |
| --- | --- |
| Default (empty) | Patch parsing, serialization, selection, live documents, and VU calibration |
| `native` | Compile the pinned Pd C engine and expose `native::Engine` |
| `web` | Browser integration feature; audio runs in the separate Emscripten engine |
| `web-assets` | Expose embedded `web_assets::FILES` and the `web_assets::stage` library function |

`model::Patch` represents nested canvases, arrays, widgets, and connections.
`live::LiveDocument` supplies stable runtime IDs for incremental edits. Unchanged
objects retain their state across movement, rewiring, and edits to other objects.
Replacing an object's creation text recreates that object. Unsupported document
records return an error rather than silently replacing the document.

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

The Rust layer is MIT-licensed. The bundled engine retains upstream BSD notices
in `LICENSE-PD.txt`; the FFT attribution is in `LICENSE-FFT.txt`. Both notices
are included by the browser asset staging API. Native sources come from
`pd-engine-sys`, which retains the source-level notices.
Publication is restricted to crates.io. Metadata and package validation are
tracked in the repository's `RELEASING.md`.
These instructions describe the local source integration.

Live abstraction views expose the existing canvas through `editor_view`. `LiveDocument::scoped` applies structural edits to that canvas through `editor_sync`, preserving its parent connections, sibling instances, and unchanged object state. Runtime snapshots include nested inline subpatches and array data. Hosts must keep the scope owner and stable node IDs returned by the runtime.
