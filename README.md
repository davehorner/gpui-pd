# gpui-pd

Rust / GPUI Kit patch editor with the official Pure Data sources compiled directly to WebAssembly. The build and browser runtime do **not** use npm, Vite, or the third-party `libpd-wasm` package. Its checkout was a reference only and is not part of the build.

The editor is a Rust reimplementation of Pd's editing interface, with live
structural edits, nested subpatches, arrays, GUI widgets, multi-selection,
clipboard operations, and Pd keyboard bindings. It can run standalone or mount
inside an existing GPUI Kit application.

JavaScript shell applications can embed the full native workspace through the
`shell-bindings` feature and `gpui-pd-shell` host. See the
[shell bindings guide](docs/shell-bindings.md) for the component, library API,
and hot-reload workflow.

The standalone Help browser is titled **gpui-pd** and starts with a random help
patch. Run `cargo run --features shell-bindings,ext-else,ext-cyclone --bin gpui-pd-shell -- run -d scripts/help-browser`.
Its filtered playlist records WAV audio, console messages and scoped test results,
updating searchable metadata as each audition finishes. See the
[Help catalog and capture guide](docs/help-library.md).

## Offline tours and signed canvas coordinates (0.1.7)

Shell apps can bundle recorded tours using `assists` in `pd-app.json`. The editor
provides Play, Pause, Resume and Stop without MCP, a model connection or sign-in.
Tour thinking/narration annotations are transient and use the pointer blue.
Negative object coordinates now render, scroll and hit-test correctly without
moving the original patch. See [offline assists](docs/assists.md).

Fullscreen can show or hide window controls. Icon menus expose window modes,
the app menu and a Dock toggle. JavaScript output uses a dismissible three-line
overlay instead of automatically opening the dock.

## Fullwindow and workspace controls (0.1.6)

Shell apps can start in borderless fullwindow mode with draggable window controls.
Document headers, menus, toolbars and docks are controllable through MCP and
JavaScript. Window menu entries show visibility and toggle their panels. See
[workspace controls](docs/workspace-ui.md).

This release uses published gpui-pre 0.3.16. Its known accessibility prepaint retry
issue remains until a new snapshot includes upstream GPUI PR #423.

## Assistant and offline tours (0.1.5)

The editor now has separate Assistant and MCP docks, contextual tours with a
virtual pointer, yellow object highlights, source-line links, device read aloud,
and visible incremental editing. JavaScript and MCP share the same controller.
Assistant notices include new Pd console errors. Android/WASM assistants connect
through a desktop bridge; live model interaction requires the `mcp` feature and
a separately available signed-in Codex host.

Record and replay assistance timelines without a model connection. Offline replay
includes pointer movement, narration, highlights and patch operations; model wait
time is omitted by default. Android and Windows recording commands export MP4
with device audio and narration; companion assets are not bundled in timelines. See [assistance timelines](docs/assists.md),
[workspace controls](docs/workspace-ui.md), and [MCP setup](docs/mcp.md).

Source is editable live, the sidebar is resizable and scriptable, console output
tails automatically, and Pd errors can appear over the document.

Build from this checkout using the [justfile](justfile); see
[portable build commands](docs/building.md).
Replay a saved assist on a USB-connected phone with
`just play-assist-android file.assist.json`; playback disables the model backend
and uses the saved narration, highlights and virtual-pointer timeline.
Use `just play-assist-native file.assist.json` to replay the same file on desktop
with the model disabled.
On Windows, `just record-native file.mp4` records the editor window and speaker
output; `just record-assist-native file.mp4 "Show me around"` also creates a
replayable assist timeline. See the build guide for recording options.

## Shell and tutorial integration

Version 0.1.4 adds reusable shell bindings, optional native ELSE/Cyclone support,
MCP control, configurable embedded-app libraries, and optional runtime help
from [pd-help](https://github.com/davehorner/pd-help/releases). See
[packaging profiles](docs/packaging-profiles.md) for lean builds without help,
GStreamer or MCP. The previous release is 0.1.3.

| Location | Owns |
| --- | --- |
| `pd-engine-sys` | Pinned Pd/ELSE C sources, MIT compatibility substitutes, and native editor bridge |
| `pd-runtime` | Document parsing, live GOP/array snapshots, safe engine APIs, and DSP state |
| `gpui-pd` | Editor rendering/input, native audio host, reusable shell bindings, and `gpui-pd-shell` |
| Separate `Live-Electronics-Tutorial/app` repository | JavaScript app, title bar, catalog setup, and repository catalog loader |

The tutorial app embeds the same editor component. It does not have a separate
Rust application or a fork of the editor. Lesson patches, pictures and samples
are read directly from the tutorial repository tree; they are not embedded in the Pd crates.

From this checkout, then from the tutorial app directory:

```powershell
cargo install --path . --features shell-bindings,ext-else --bin gpui-pd-shell
# In ../Live-Electronics-Tutorial/app:
gpui-pd-shell dev -d .
```

The optional `ext-else` feature propagates through all three crates. It adds
the reviewed source allowlist documented in [ELSE support](docs/ext-else.md); GPL-derived implementations
are excluded, with MIT/BSD substitutes where needed. Default builds remain
vanilla Pd. The shared engine also serves browser AudioWorklets and Android wrappers.
Validation covers selected fixtures, not every extension help patch.

ELSE support includes live display text/size/color updates, waveform arrays,
meter scales and feedback, gain/mute/DSP controls, GIF pictures, and keyboard
velocity/glissando with note-off on release outside the canvas. Native fixtures cover load/render, graph-on-parent controls, embedded arrays and
interactive widgets. Object availability and clean help loading are not proof
of complete playback or UI parity; see the scoped help audit and limitations.

See [ELSE scope, licensing and limitations](docs/ext-else.md),
[shell APIs](docs/shell-bindings.md), and the separate
[tutorial app README](https://github.com/davehorner/Live-Electronics-Tutorial/tree/master/app).
The app changes are local too; that repository link may not show them until pushed.


Canonical source: [davehorner/gpui-pd](https://github.com/davehorner/gpui-pd).
This release pairs `gpui-pd 0.1.8` with `pd-runtime 0.1.5` and `pd-engine-sys 0.1.5`. The tested
minimum toolchain is Rust 1.100; older compilers have not been verified.
See [RELEASING.md](RELEASING.md) for package checks and release order, and the
[upstream change review](docs/upstream-changes.md) for the outstanding engine,
e_midi, Visible Dave, and Windows BLE changes.

## Screenshots

The standalone browser editor, with subpatches, an editable waveform array,
GUI widgets, the sidebar, and the console dock:

![gpui-pd editor showing subpatches, an array and GUI controls](docs/screenshots/editor-overview.jpg)

The original upstream Classic Subtractive Synth example, loaded with its
companion objects and running in the Pd AudioWorklet:

![Upstream Pd Classic Subtractive Synth running in gpui-pd](docs/screenshots/classic-synth.jpg)

## Crates and features

| Crate | Responsibility |
| --- | --- |
| [`gpui-pd`](https://crates.io/crates/gpui-pd) | GPUI Kit editor, workspace, host adapter, and 17 upstream examples |
| [`pd-runtime`](https://crates.io/crates/pd-runtime) | UI-independent document model, live editing, and optional native/browser audio; [source guide](crates/pd-runtime/README.md) |
| [`pd-engine-sys`](https://crates.io/crates/pd-engine-sys) | Pinned upstream C sources, compatibility code, and unsafe FFI; [source guide](crates/pd-engine-sys/README.md) |

For `gpui-pd`, `ui` and `bundled-library` (17 core examples) are enabled by default.
Help is on by default and fetched at runtime. `help-none` is the only help Cargo
feature; it disables native help downloads. Browser builds use `-HelpNone`.
Per-library help features are removed; DSP extension features remain independent.
No downstream
site stages help patches: the runtime fetches the named catalog first, then
downloads and caches a pinned library pack when a help patch is opened. Disable default
features for a lean embedded host; `shell-bindings`, `ext-else`, `ext-cyclone`,
`mcp` and native-only `media-gstreamer` are independent opt-ins. `native-host` adds CPAL audio and
native file actions; `shell` adds the native GPUI Shell JavaScript dock;
`web-assets` enables the static exporter without requiring the UI. The browser
uses its own JavaScript engine. Neither this crate nor the runtime owns e_midi's
application songs; e_midi embeds them directly behind its optional `pd` feature.
Browser playback passes e_midi's embedded patches and instruments directly to
the AudioWorklet, like MIDI timelines. The editor receives its embedded song
manifest and bytes through `prepare_browser_host_with_library`; no song files
are staged or fetched. e_midi's `pd-web-assets` feature exposes only the shared
engine, loader, worklet, and notices through `pd::web_assets()` or
`pd::write_web_assets`. Visible Dave stages those runtime files automatically;
there is no separate runtime or song asset executable.

## Build and serve

Prerequisites: Rust, Git, Python 3 and a native Rust build toolchain. On Windows:

```powershell
# Once: install workspace-local Emscripten 7.0.4 and wasm-bindgen 0.2.130,
# obtain the pinned official Pd checkout, and install the Rust WASM target.
.\scripts\setup.ps1

# Builds both the upstream Pd engine and the optimized Rust UI; packages dist/.
.\scripts\build-web.ps1

# Serve the static output, with optional precompressed gzip files.
python scripts/serve.py
```

Open http://127.0.0.1:8080. Deploy the contents of `dist/` to any HTTPS static host. No Node/npm server is needed. The SDK itself includes Node as an Emscripten compiler tool; neither the application nor its build uses npm packages.

This is the standalone editor. For Visible Dave's integrated build, run
`scripts/build-visible-web.ps1`, then serve
`python scripts/serve.py --directory vendor/1-visible-dave/dist/web --port 8083`
and open `http://127.0.0.1:8083/?pd`. A `?build=...` query does not select a
different build. Native standalone audio and scripting can be launched with
`cargo run --features native-host,shell`.

`build-web.ps1` defaults to a release build: Rust size optimization, thin LTO, one codegen unit, stripped symbols, and browser-compatible `wasm-opt -Oz`. The C engine uses `-O3 -flto`. `dist/build-info.json` records the exact Pd revision, asset sizes, gzip sizes and SHA-256 hashes. The script also writes `.gz` assets; production hosts should serve these with `Content-Encoding: gzip`, or provide their own compression.

For UI iteration, `build-web.ps1 -SkipEngine` reuses the existing engine. `-Debug` skips release optimization. Use the full command when engine sources change.

## GitHub Pages hosting

[`.github/workflows/pages.yml`](.github/workflows/pages.yml) builds the standalone
editor with pinned Rust, Emscripten, and wasm-bindgen tools, validates its assets
and engine, and deploys the static site to GitHub Pages. Pushes to `main` or
`master` and manual **Run workflow** runs build the editor; only the repository's
default branch deploys. Pull requests run the build and checks without deploying.

In GitHub **Settings ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ Pages ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ Build and deployment**, select **GitHub Actions**.
After the workflow is pushed to the repository and runs successfully, its
`github-pages` deployment links to the hosted editor. For the standard project
site this is `https://davehorner.github.io/gpui-pd/`; custom domains also work.
No crates.io token or npm packages are needed for hosting. Node is used only by
the build tools and regression tests. The workflow uploads the whole `dist/`,
including both WASM modules, worklets, examples, companion files and notices.

## e_midi / Visible Dave integration

Visible Dave also hosts the full editor at `?pd` (desktop: `--pd`, built with
`pd-editor`). Its Pd tab mounts the same GPUI dock/sidebar workspace inside the
existing application. Music, Pd, and Demo navigation preserves the player and
connection. Browser editor audition has its own Pd instance; leaving Pd suspends
that audition and returning does not restart it. Editing a patch does not yet
replace the synchronized e_midi instrument patch. Desktop and Android use the
optional `native-host` adapter: CPAL audio from an isolated upstream Pd instance,
Windows file dialogs and Android's Storage Access Framework document picker.
Open imports a patch, Save exports ordinary Pd source, and Start/Stop DSP controls
the editor instance. Native live edits and widget messages reach that instance;
the floating monitor shows its stereo output with volume and mute. Leaving Pd
stops editor audition. Starting native editor DSP pauses local e_midi playback.

Hosts can use `gpui_pd::embedded_workspace(window, cx)` after initializing GPUI
Kit, or `embedded_workspace_with_host(Rc<dyn EditorHost>, window, cx)` to supply
audio/file/script actions. The editor never creates an application in this API.
`embedded_workspace_with_examples` accepts a host-provided catalog. Visible Dave
wraps the component in a GPUI Kit dock with Music and Pure Data tabs, supplying
e_midi's embedded Pd song metadata and browser asset library. The standalone
editor ships only upstream examples; song data remains owned by e_midi.
View ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ Floating VU monitor enables a compact overlay across all app views.
Drag its title to move it, or drag either stereo meter bar to adjust volume.
Mute preserves playback; peaks hold for two seconds then fall automatically.
The close button sits beside Mute.
Browser hosts retain their GPUI `ApplicationHandle` with `retain_application`
and forward the editor command/focus exports; Visible Dave demonstrates this.
`set_active(false)` disables editor clipboard interception and suspends browser
audition. The standalone entry point continues to launch its own application.

`gpui-pd-assets` stages the browser host, worklet, engine, library and notices.
Use `--no-default-features --features web-assets` to stage assets without building
the GPUI UI. By default the export is self-contained. To share the engine with a
host's existing runtime, add `--shared-runtime ../../pd-runtime`; the URL is
relative to the exported editor's `web/` directory. Export into a clean directory
when changing modes. Visible Dave uses this option to ship a single Pd engine.
Visible Dave uses the crates.io Pd dependencies. Its `scripts/stage-pd-editor.py`
installs the published asset-only exporter and shares the runtime engine with
e_midi. `scripts/stage-visible-pd.py` remains an optional development snapshot
tool; normal viewer builds do not use that snapshot. Canonical source remains
in this workspace. See [RELEASING.md](RELEASING.md) for release steps.

The workspace contains `pd-engine-sys` (pinned Pd C sources), `pd-runtime`
(patch model, live editing, native PCM and browser worklet), and `gpui-pd`.
The three crates declare versioned registry dependencies and publish to crates.io.
The five Pd arrangements and their matching MIDI timelines are embedded directly
inside e_midi under `vendor/1-visible-dave/vendor/e-midi/e_midi/puredata`, enabled
by its optional `pd` feature. There is no separate song-content crate.
The `puredata/` folder sits beside `midi/` and contains the `.pd` entry files and
their supporting abstractions. e_midi's native and browser players accept
`portable::AssignedSong` via `assign`, selecting the renderer by `.mid`/`.midi`
or `.pd`; native hosts also have `assign_file`. Files can come from outside the
linked catalog: native paths resolve sibling files, and browser hosts supply
companion bytes in `AssignedSong::assets`, including binary samples. Shared
assignments must match content embedded on every participant; e_midi exchanges
identities and hashes rather than transferring files. Deterministic standalone
patches follow elapsed DSP time and catch up silently on a late join. The five
embedded arrangements retain their MIDI transport timelines.

`vendor/1-visible-dave` enables these through e_midi's optional `pd` feature.
Its song picker includes the original 15 MIDI/effect entries plus five Pd songs.
The three ragtime songs retain their MIDI and Stage II Pd versions. The extra
Rock variants are removed, and Stage II has no opening crash.
Selecting a song chooses its renderer automatically. e_midi schedules the Pd
instrument events from the same timeline used for parts, group gates, host
deadlines, late joining and drift correction. Pd's independent score clock is
not started. All Pd songs start at transport zero, without a four-beat count-in.
The demo's stereo RMS/peak meter measures output after master gain; Mute leaves
the shared transport running. Each editable song patch also has stereo meters
and its own Mute toggle.

Build the optimized demo with `scripts/build-visible-web.ps1`, then serve
`vendor/1-visible-dave/dist/web` as static files. Build the Android APK with
`vendor/1-visible-dave/scripts/build-android.ps1` (Pd is enabled by default).
Open `?music` for the dedicated GPUI Kit music page: a collapsible song tree,
transport, stereo meters, mute, and shared-playback controls. Selecting a song
starts it immediately. Group checkboxes select Pd, MIDI, Effects, Salsa,
Bachata, or the six-song Preset (Entertainer, Maple Rag, and Winners in MIDI and
Stage II Pd). Overlapping groups reflect the same individual song selection.
Play selected runs checked songs in catalog order; Loop song repeats the current
song, and Loop playlist wraps the checked playlist. Network guests follow their
host's transport. `?demo` opens the visual demo. For desktop, run
`scripts/build-visible-desktop.ps1`, then `target/debug/visible-dave.exe --demo`
or `--music`; the standard build includes scripting and the Demo tab.

LAN hosting uses random ports and preserves the current song and playback
position. The QR dialog includes Host LAN and a Close on connect checkbox.
Valid pairing codes connect automatically after camera or image decoding;
Join music remains available for retries when the host cannot be reached.
Joining plays a local Coin cue without changing the shared score. Joined
devices retain the host pairing in memory and can show its QR again, labeled
with the current connection; no QR file export or disk persistence is required.

Android uses app-private patch storage and the native e_midi/CPAL audio path.
Recoverable AAudio underruns do not stop its transport. On Android API 26ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Å“27,
Pd's `[file glob]` reports an error because Bionic has no glob API; the bundled
songs do not use that object. API 28+ uses the platform implementation.

Reproducible playback checks, without npm:

```powershell
node scripts/test-pd-demo.mjs
node --test vendor/1-visible-dave/vendor/e-midi/e_midi/tests/browser-audio.test.mjs
python scripts/test-android-pd.py --serial YOUR_ADB_SERIAL
```

The first test runs every complete embedded MIDI timeline through the actual Pd
WASM worklet and e_midi browser transport, checking note counts, stereo meters,
mute, host deadlines, late joins, drift and rapid song changes. The Android test
uses the debug APK's guarded test-intent API and reads actual device output
meters and transport positions. It writes `target/android-pd-results.json`.

## Editor

The real Rust GPUI Kit interface has a sidebar, dockable patch panel, console and JavaScript dock. The canvas uses Pd-style boxes, message shapes, inlet/outlet markers, GUI widgets, patch cords and scrolling.

- **Subpatches:** double-click a `pd` box to enter and use **Parent** to return. The breadcrumb identifies the active canvas. Editing and connections apply to that canvas; undo/redo includes the complete document tree. Parent/child canvases retain separate scroll state.
- **Arrays:** graph-on-parent array previews, saved `#A` samples, and sample drawing in run mode. Edits are sent to the real Pd array. Native hosts and the browser worklet poll arrays to reflect DSP changes in the display. **Properties** edits array name and size.
- **GUI widgets:** bang, toggle, horizontal/vertical sliders, horizontal/vertical radio, number box, canvas and VU rendering. Interactive controls send messages into Pd; numeric output is reflected in the interface. Sliders support linear/logarithmic ranges. **Properties** edits dimensions, ranges, labels, colors and send/receive symbols where applicable.
- **Selection:** Shift-click toggles objects; drag empty canvas space for a selection rectangle (Shift adds to it). Drag any selected object to move the whole group. Arrows move the selection by one pixel; Shift+arrows move ten. Movement preserves relative positions and stops the group at the canvas edge. Delete removes the group and its attached cords as one undoable edit.
- **Clipboard:** Ctrl+C/X/V copy, cut and paste standard `.pd` text through the system clipboard; Ctrl+D duplicates. Internal cords, nested subpatches, arrays and attached records travel with the selection. Boundary cords stay behind. Pasted objects receive new runtime IDs; the originals keep running. Paste also accepts Pd fragments without a canvas header.
- **Objects:** sidebar Put items and Pd Put shortcuts add objects at the last canvas pointer position. Ctrl+1/2/5 focus the text field; Enter commits and returns to the canvas. Click an outlet, then an inlet to connect. Escape clears selection and cancels a pending cord.
- **Text:** select an object and edit its text in the field above the canvas. In run mode that field sets numeric/symbol values. Ctrl+E switches edit/run mode. Ctrl/Command-click operates controls temporarily while editing. Comments and decorative canvases do not intercept control clicks in run mode.
- **Files:** Open reads a `.pd` document, including nested canvases and arrays. Save downloads the source without runtime bridge objects. Original slider/toggle/radio help patches are regression fixtures.
- **Audio:** Start DSP initializes the AudioWorklet and loads the patch. Stop DSP suspends audio. Structural edits update the running canvas automatically: creating, replacing, deleting, moving and rewiring objects, nested subpatches, arrays and GUI widgets. Stop/Start resumes the same engine. Unchanged objects keep their state; changing an object's creation text recreates that object. Opening a different document replaces the running patch.

The startup `patches/editor-demo.pd` contains a nested voice, waveform array and common GUI controls.

## Music example library

Expand **Music examples** in the sidebar and select a title. It loads and starts the selected Pd patch with its supporting abstractions and samples. **Play** retriggers instruments or starts their clock; **Stop** (Ctrl+.) pauses playback. The source patch remains editable live.

The core editor includes 17 upstream examples: an analog sequencer, Shepard tone, classic subtractive synth, Risset additive bell, phase and sweepable FM, ring modulation, shaker texture, granular sample loop, delay feedback instrument, pitch shifter, phaser, smooth sample loop, scratch sampler, phase vocoder, timbre stamping and a polyphonic preset synth. Spectral examples have their own sidebar group. Scratch sampler's Play sweeps the sample once; its read-point slider supports manual scratching. Example selection replaces the current document; Undo retains the previous patch.

Visible Dave adds e_midi's embedded Salsa, Bachata and three Stage II songs through the host catalog API. These examples live inside e_midi, outside the core editor package. Regenerate the Stage II arrangements with `python scripts/build-rock-examples.py`; their opening crash is omitted. The original MIDI versions remain embedded in e_midi.

`scripts/package-library.py` packages the unmodified sources, their BSD license, 162 dependency/sample assets, SHA-256 checksums and the exact upstream revision. Assets retain their original directory structure for relative sample loading. The engine compiles upstream `bob~` for the classic synth and `lrshift~` for spectral processing, and loads standard `output~`, `adsr`, `partial`, `shepvoice` and reverb abstractions. Playback sets the original output volume and sends the same start/trigger messages as the original controls; it does not rewrite the music patches.

Browser scripts can use `await pd.examples()`, `await pd.openExample('analog-sequencer')`, and `pd.playExample()`. The library uses static files and needs no npm server.

## Keyboard shortcuts

Bindings follow the pinned upstream `tcl/pd_bindings.tcl`. Use Ctrl on Windows/Linux or Command on macOS, with the patch canvas focused. Text fields and the JavaScript dock keep their own text editing shortcuts.

| Keys | Action |
| --- | --- |
| Ctrl+A / Escape | Select all / select none, cancel connection |
| Ctrl+C / X / V / D | Copy / cut / paste / duplicate |
| Delete / Backspace | Delete selected objects or cord |
| Arrows / Shift+arrows | Move selection 1 / 10 pixels |
| Ctrl+Z / Ctrl+Shift+Z | Undo / redo |
| Ctrl+E | Toggle edit/run |
| Ctrl+1 / 2 / 3 / 4 / 5 | Object / message / number / list / comment |
| Ctrl+Shift+B / T / N | Bang / toggle / number box |
| Ctrl+Shift+V / J | Vertical / horizontal slider |
| Ctrl+Shift+D / I | Vertical / horizontal radio |
| Ctrl+Shift+U / C / G / A | VU / canvas / graph / array |
| Ctrl+K | Connect selection; insert/bypass/disconnect with 1ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Å“3 objects |
| Ctrl+T | Insert a trigger/pass-through on a cord; expand typed fanout, remove unused trigger outlets, or add a leftmost anything outlet |
| Ctrl+Shift+R | Tidy selection (or all objects if none selected) |
| Ctrl+F / G | Find / find next, including nested subpatches |
| Ctrl++ / Ctrl+- / Ctrl+0 | Zoom in / out / reset; document coordinates stay unchanged |
| Ctrl+N / O / S | New document / open / save |
| Ctrl+/ / Ctrl+. | DSP on / off |
| Ctrl+R / Ctrl+Shift+L | Show console / clear console |

Browser or OS reserved accelerators may be intercepted before the page receives them; the toolbar/sidebar provide alternatives. Native OS window, printing, MIDI and preferences commands are outside the current browser editor. Trigger commands follow Pd's phase order: resolve fanouts first; with a trigger-only selection, remove unused outlets next; otherwise insert a leftmost `a` outlet. Outlet types, incoming cords, and delivery order are preserved.

## JavaScript

The browser JavaScript dock tab runs user-authored ES modules on the UI thread:

```javascript
pd.print(pd.snapshot()); // full nested document
pd.enter(8);             // enter the demo's voice subpatch
pd.print(pd.current());
pd.parent();
const oscillator = pd.add('osc~ 440', 400, 150);
pd.undo();
```

Selection APIs: `pd.select(indices)`, `pd.selection()`, `pd.selectAll()`, `pd.copy()` / `pd.cut()` (return Pd text), `pd.paste(source)` (or omit the source to use the internal clipboard), `pd.duplicate()`, `pd.delete()`, `pd.nudge(x,y)`, `pd.connectSelection()`, `pd.triggerize()` and `pd.tidy()`. Mutations are undoable and reach the running engine immediately.

Other APIs: `pd.source()`, `pd.load(source)`, `pd.connect(from, outlet, to, inlet)`, `pd.disconnect(index)`, `pd.redo()`, `pd.sendFloat(receiver, value)`, `pd.sendBang(receiver)` and `pd.sendMessage(receiver, selector, values)`. Browser scripts run with page permissions, not on the audio thread.

**Tests > JavaScript onload / onbang** uses real `[js name]` objects connected by Pd wires. `[loadbang]` bangs `[js onload]`, whose embedded `[text define -k onload]` source creates a **js creation** button wired to `[js onbang]`. Clicking that button executes `[text define -k onbang]`, removes the generated controls and creates the working demo. JavaScript runs on the foreground host, outside the audio callback, on desktop, Android and WASM.

Click either `[text define -k name]` in Run mode (or double-click in Edit mode) to open its named text editor. **Save text** or **Ctrl+S** updates that buffer; **Save .pd** persists the embedded source. The JavaScript console remains available for interactive commands. Native code runs with a one-second evaluation limit; scheduled Pd messages run asynchronously.

The JavaScript console is available on desktop and Android with `native-host`, and in WASM with browser JavaScript. Open **Window > JavaScript Console**. **Inspect example** reports the current patch without changing it. **Demo example** is the default script; **Run JavaScript** loads the editor demo, changes frequency and triggers a waveform change each second for 15 seconds, then closes the gate to silence the voice. Replaying cancels the previous run. The patchÃ¢â‚¬â„¢s **js demo** bang runs its embedded `[text define -k demo]` script via `[js demo]`; click either the `[js demo]` object or its text object to read or edit it. Another bang cancels the prior animation and restarts its timing. `pd.scheduleMessage(delayMs, receiver, selector, values)` schedules Pd messages without blocking the UI. **Stop** pauses it. Native evaluation uses QuickJS with a fresh context per Run, a one-second execution limit, and bounded memory; JavaScript errors appear below the source. The same `pd` editing API applies to the current abstraction view.

The optional native GPUI Shell panel uses GPUI Shell 1.0.0 with its QuickJS/JIT runtime:

```powershell
cargo run --features shell
```

The Shell view lives in `scripts/pd-shell/main.js` and imports `command` from the registered `pd` host module. It edits the same Rust document. Shell is native-only; browser scripting uses the browser's JS engine. Enable `native-host` for standalone native audio and desktop file dialogs. Visible Dave enables it on desktop and Android and supplies Android's document picker. Android imports one document at a time; external sibling abstractions and sample files must be bundled by the host or present in its search paths.

## Verification

```powershell
cargo test --features native-host --lib -- --test-threads=1
cargo test -p pd-runtime --features native -- --test-threads=1
cargo check --features shell
node --test scripts/test-engine.mjs scripts/test-live-engine.mjs scripts/test-trigger-engine.mjs scripts/test-editor-host.mjs scripts/test-pd-runtime.mjs scripts/test-pd-output-meter.mjs
python scripts/package-library.py
node scripts/test-library-engine.mjs
node scripts/test-console-example.mjs
node scripts/test-rock-examples.mjs
python scripts/verify-pd-packages.py
.\scripts\build-web.ps1
```

The Node commands require no npm packages; use the SDK's Node executable if Node is not on PATH. The engine smoke test instantiates our engine, checks a nested oscillator's audio samples and message feedback, and reads/writes a Pd array. The trigger regression runs the actual Rust transformations in the real Pd WASM engine, then compares float, bang, symbol, list and generic-message traces before/after/undo/redo. It also checks audio samples and verifies that invalid typed-inlet input reports a Pd error instead of trapping.

The live engine regression compares sample-for-sample oscillator output against an untouched engine through structural edits, and checks stable object addresses, counter state, nested edits, widget routing, array resize/rename and sample restoration. The music library regression loads every real upstream patch with its dependencies, verifies finite non-silent audio, checks asset hashes, and confirms live edits preserve existing object identities.

Comment display is compared against the actual upstream Pd binbuf for the music catalog. The focused music checks exercise `output~` volume/mute, Poly Synth Store/Recall, and populated sample arrays. Device audits can be limited with `scripts/test-native-upstream.py --examples shaker,poly-synth,shepard,sample-loop,smooth-loop,scratch-sampler,delay-loop` (add `--serial SERIAL` for Android, or `--directory PATH` for a desktop debug build launched with `VISIBLE_DAVE_PD_TEST_DIR=PATH`).

Model tests cover nested serialization, deletion reindexing, malformed nesting, escaped semicolons, text widths, log slider mapping, runtime bridge isolation, selection clipboard isolation, fresh copy IDs, group movement, connection insertion/bypass, trigger order, tidy behavior, shortcut mappings, and original upstream GUI help patches.

The native catalog regression loads all 17 upstream examples and checks actual
stereo PCM and missing-dependency diagnostics. The package verifier copies only
Cargo-listed distribution files and uses a fresh build directory. It does not
publish crates or deploy a site. `RELEASING.md` documents the separate desktop,
Android-device, and real-browser AudioContext audits; command-line engine tests
do not establish that device permissions, gestures, or file pickers work.

## Remaining parity work

The editor re-creates Pd's frontend in GPUI Kit. Remaining parity work includes
arbitrary externals, advanced data-structure/scalar editing and drawing, original
dialogs, remaining window/media commands, and custom GUIs outside the supported
set. Runtime GOP controls and waveform arrays are supported. Bang feedback
flashes are timed, but full upstream hold behavior is not reproduced. Port
layouts outside common objects are still inferred. Part 1's intentional DSP-loop
lesson reports a loop; `[pd~]` now uses an [embedded child instance](docs/pd-child.md). Reverb/pluck
compatibility substitutes are not acoustically identical to ELSE originals.

Unsupported document records are rejected before replacing the document. The parser preserves GUI arguments, nested restore records, coordinates, numeric array contents, attached text widths and nonnumeric `#A` payloads it encounters. No external application source is silently discarded.

## Upstream and notices

`engine/pure-data-revision.txt` pins `pure-data/pure-data` to `35d40769d4d6130c017c6fddc93ed74c8dabf0f6`. `scripts/build-engine.py` reads its own `libpd/Makefile` source lists and builds the embedding API already included in upstream. It does not use Plugdata's fork, a separate libpd source tree, or another project's WASM binary. The upstream checkout is unchanged. At build time, a generated copy of `m_obj.c` registers upstream's existing `_inlet_wrong` adapter for three typed-inlet error handlers; this fixes their function signatures for WebAssembly without requiring callback emulation for the vanilla engine. The full external engine enables callback-cast compatibility for legacy ELSE/Cyclone registrations, preserving native calling semantics under WASM's strict function-table signatures. The adapter and debug/release mode are recorded in engine provenance. `build-engine.py --debug` retains function names and runtime assertions for diagnostics; normal builds remain optimized.

`Cargo.lock` pins Rust dependencies. BSD, Apache and font notices ship in `public/licenses/`. The upstream help-patch fixtures retain their BSD attribution in `tests/fixtures/NOTICE.txt`. Review the complete dependency inventory before public distribution.

The engine's OOURA FFT attribution is retained separately in
`public/licenses/Ooura-FFT.txt` and the engine/runtime crate license files.

The standalone editor offers **Window > Floating VU monitor** with stereo RMS/peak meters, peak hold, a draggable header, mute, and volume adjustment by dragging either meter bar. Custom native editor hosts can provide `EditorHost::output_levels`, `mute_output`, and `volume_output` to connect the monitor to their output.

Open an example directly with `?example=1.poly.synth.pd` (or `?pd&example=1.poly.synth.pd` in Visible Dave). Examples start in run mode with DSP requested; browsers may require a first click to unlock audio. Runtime graph-on-parent controls operate the real abstraction instances, including preset Store/Recall and output controls. Browser preset text changes are retained in local storage. The console dock starts closed and can be opened from Window > Pd Window.

Open the Help catalog with `?catalog`, or a help patch with `?help=pd-help-osc~-help.pd` (unique help filenames and object names also work). **Play results** shares the filtered playlist and duration in the URL. Auditions default to **5s**, with 1–4 second options alongside the longer durations. See the [Help catalog guide](docs/help-library.md).

**Tests > GOP controls & embedded arrays** loads the embedded silent regression patch and its companion abstraction. It exercises ordinary GOP controls, live abstraction navigation, local arrays, and mouse/touch array editing.

Abstraction views edit the existing instance live: add, replace, move, delete, connect, copy/paste, and undo/redo without reloading the parent or restarting DSP. Each open instance has its own undo history. Nested subpatches and arrays retain their runtime IDs. Save from an abstraction view exports that abstraction; unsaved edits affect only the current instance, and reopening the example discards them.

Comments wrap at the saved Pd character width (including `, f N` and `#X f N`) and display Pd punctuation and semicolon (`\;`) line breaks. Literal `\n` is not a line-break extension.

Native tutorial hosts can opt into [permissive ELSE extension support](docs/ext-else.md) with `ext-else`.

## Optional external libraries

`ext-else` enables the curated ELSE selection.
`ext-cyclone` enables the 50-class Cyclone selection and upstream DSP-toggle abstraction. Both are opt-in
and may be combined; neither changes default vanilla builds. Use explicit
`cyclone/` names to avoid collisions. The current external-library integration
is shared by native and the full browser engine. The standalone browser build
uses `scripts/build-engine.py --extensions all`, including the same reviewed
ELSE/Cyclone source adapters and runtime abstractions. The minimal engine build
without that option remains vanilla. GStreamer is not included in WASM.

The sidebar groups reference patches under **Help > Pure Data, Cyclone, ELSE**.
Pure Data includes 146 pinned reference patches and seven companion text files
on every platform. External features add all 836 unmodified Cyclone/ELSE help
patches and their reviewed companions under the same Help section.
See [help library packaging](docs/help-library.md).
Descriptions show audit status; many objects still need implementation. See
[the help-driven backlog](docs/extension-help-plan.md). Build the native
editor with `cargo run --features native-host,ext-else,ext-cyclone --bin gpui-pd`.

See [Cyclone support](docs/ext-cyclone.md) for classes, source pins, licensing and tests.

Embedded `pd~` supports child audio, messages, and Start/Stop without a separate
Pd executable. See [supported behavior and limits](docs/pd-child.md).

Optional `media-gstreamer` enables native GStreamer decoding for `else/player~`.
Pd owns the playback clock, arrays, audio output and meters. It requires the
native SDK/plugins and is excluded from default builds. [Backend details and tests](docs/media-gstreamer.md).

### Optional MCP editor control

Build the shell with `--features mcp` and set `GPUI_PD_MCP_PORT=8765` to expose a local Streamable HTTP endpoint at `http://127.0.0.1:8765/mcp`. MCP clients can discover mounted workspaces, inspect patches and console errors, open examples, send Pd messages, edit live structures, and control DSP, volume and mute. Requests use the existing editor commands on GPUI's thread. Normal builds have no MCP dependency or listener.

See [MCP setup and tools](docs/mcp.md), including the live regression checker. Native Android hosts can start the same endpoint with `start_mcp`; browser/WASM editors connect through the token-authorized WebSocket relay. See the guide for USB forwarding and browser setup.

Embedded app help profiles and lean shell builds: [packaging profiles](docs/packaging-profiles.md).


## Runtime help releases

Help content is maintained in [pd-help](https://github.com/davehorner/pd-help),
not embedded in the gpui-pd crates or staged into downstream Pages outputs.
`help-release.json` pins release URLs, sizes and SHA-256 hashes. The release
manifest assigns every help file a stable ID, object name, library and path;
this populates the TOC before patch/media packs are fetched. Catalog JSON uses
transparent HTTP compression; verification hashes decoded JSON bytes.

Native hosts enable all help by default; add `help-none` to disable it.
Browser hosts use `enabled: false` with
createHelpLibrary and pass its manager to attachEditor. Packs are fetched only
when opened; native caches use GPUI_PD_HELP_CACHE (or the OS cache directory),
and browsers use IndexedDB. Hash/size and archive-path validation precede mounting.
The published mirror supports HTTPS/CORS and versioned URLs.

For a developer machine:

```text
python scripts/fetch-help.py --profile default
python scripts/fetch-help.py --profile default --offline
```

This explicit command verifies and extracts selected packs into target/pd-help;
it does not modify upstream patch bytes or add help to a downstream build.
See [help distribution](docs/help-distribution.md) for API and cache details.

Build and development commands are available in the root [justfile](justfile), following the chord-bank shell template: `just doctor`, `just run`, `just dev`, `just web`, and `just serve`. See the [cross-platform build guide](docs/building.md) for native/mobile targets, feature selection, tests and Pages artifacts.

### Assistant read aloud

The MCP chat has an opt-in **Read aloud** toggle using installed device voices. Native platforms use the MIT-licensed `lector-tts` Rust crate; WASM uses retained Web Speech API callbacks. Tours narrate each visible pointer target and wait for speech completion before moving on, at the current zoom. **Stop** cancels both narration and movement. While active, the status bar shows virtual-pointer coordinates and speech state; click it to stop. Device voice availability varies by platform. No OpenAI speech API key or usage charge is required.

Assistant tours can highlight referenced controls in translucent yellow and show their live Pd source lines. The embedded assistant draws visible cable previews between measured ports before connecting objects; whole-source replacement is rejected for assistant edits. Tour and editing skills are included in fresh sessions.

### Save Patch Folder

File > Save Patch Folder exports the active patch with its companion files. Desktop asks for a new destination directory. Android exports a ZIP to Downloads (Android 8/9 use the system file picker); browsers download a ZIP. The export keeps nested paths and binary files, including abstractions, audio, JavaScript, presets and `.assist.json` files. The active `.pd` uses its current live source rather than its original disk/library bytes. Browser exports include companion files written by the running Pd worklet.

The folder rooted at the active document directory is copied recursively; assets outside that directory are not implicitly copied. Keep portable companion files beneath the patch folder and use relative paths. Standard Pd/ELSE/Cyclone objects still require the corresponding engine extensions. This is an export of a patch folder, not a save of the entire multi-document workspace. Desktop requires a new destination and rejects symbolic links rather than following them outside the project. Export does not overwrite the source project or clear its unsaved-change marker.

JavaScript: `pd.savePatchFolder()` opens the desktop chooser or exports a ZIP. Desktop automation can use `pd.savePatchFolder({destination:"/absolute/new-folder"})`; MCP provides the same `save-patch-folder` command.

Regression checks: `node scripts/test-patch-folder.mjs` tests ZIP content/transport; native folder snapshot tests run with `cargo test --lib --features native-host`.

For an interactive desktop round trip, run `python scripts/test-save-patch-folder.py --url <local-MCP-url>`. It creates a disposable nested fixture, exports it, verifies the files, reopens it and checks stereo audio. Android hosts should use the updated `scripts/pd-shell/PdDeviceWindow.java` ZIP-download bridge.

### Groups

File > **New Group** creates an explicit collection. **Add Patch to Group** or **Duplicate Group Instance** adds an independent instance of the current patch. Opening examples or help does not enroll them. Each instance keeps its own edits, controls, volume, mute and playback state. The Group also saves its Session.pd mixer.

**Save Group…** writes a desktop directory containing `pd-group.json` and an `assets/` content store. **Export Group…** writes a `.pd-group.zip`; Android and WASM use ZIP downloads for both Save and Export. **Open Group…** accepts a directory, manifest or ZIP on desktop, and a ZIP on Android/WASM. Reopening asks before replacing unsaved work.

The manifest stores each immutable base patch once and records differences for each instance. Identical companion files share one SHA-256 blob, including files at different nested paths. Assets already delivered with the app are referenced by hash instead of copied into the Group. Reopening requires those exact delivered bytes; a missing or changed asset produces an error rather than silently substituting another version. Custom assets are included once. Re-saving a desktop Group does not rewrite unchanged blobs.

JavaScript: `pd.group({action:"new",name:"My Group"})`, `pd.group({action:"add"})`, `pd.group({action:"duplicate"})`, `pd.saveGroup()`, `pd.exportGroup()` and `pd.openGroup()`. MCP `group` supports `new`, `add`, `duplicate`, `remove`, `select`, `status`, `snapshot`, `save`, `export`, `open` and `import`. Native save/export/open can take an absolute `path`; explicit automation replacement uses `replace:true`.

Regression checks: `node scripts/test-group.mjs` checks differences, deduplicated assets, delivered references, corruption rejection and ZIP interoperability. Native library tests exercise directory save, incremental save, ZIP export and reopen. `python scripts/test-group.py --url <isolated-MCP-url>` tests duplicate instances and the mixer against a live desktop editor after removing access to the original patch folder. These live scripts replace only their designated test workspace.

### Save and reopen an arrangement

File > **Save Arrangement…** writes one portable `.pdarr.zip`. **Open Arrangement…** reopens it as a workspace, including every open tab (even inactive and unsaved patches), Session.pd, Scratch.pd, the selected split panes and their layout, active document, master/channel volume and mute, running/stopped state, and supported live GUI values. Custom session-mixer wiring and comments are preserved. Opening asks before replacing unsaved work. Saving the archive leaves the original patch files and dirty markers unchanged.

Each document's companion directory is included recursively, with nested abstractions, audio, JavaScript, presets and assist files. Shared folders are stored once; browser sessions with different runtime companion data get separate copies. Keep dependencies beneath these directories and use relative paths. Archives contain patch data and assets, not the Pd engine or extensions; the receiving app needs the same object support. Playback restarts from the restored patches and controls, rather than resuming an exact DSP memory/sample position. External devices and remote network services are not recreated.

Desktop saves/opens an archive using native file dialogs. Android saves to Downloads and opens through the system document picker; WASM downloads and imports the same ZIP format. Extracted companions use a fresh temporary desktop folder or an isolated browser worklet directory. Maximum archive payload: 512 MiB. Invalid manifests, duplicate/unsafe paths and checksum errors are rejected before replacing the open documents.

JavaScript: `pd.arrangement()` inspects the workspace; `pd.saveArrangement()` and `pd.openArrangement()` open the platform file flow. MCP `arrangement` accepts `snapshot`, `save` and `open`; native automation can pass an absolute `path`. Use `replace:true` only when replacement of unsaved work is intended.

Tests: `node scripts/test-arrangement.mjs` checks portable ZIP data and browser session isolation. `python scripts/test-arrangement.py --url <isolated-MCP-url>` replaces an isolated editor with a five-document fixture, removes access to the original companions, and verifies two reopen cycles, custom mixer data, unsaved tabs, controls, layout, clocks and stereo output.

Concurrent assistant-tool regression: `python scripts/test-concurrent-platforms.py --url <relay-MCP-url>` replaces the listed test workspaces with disposable two-document arrangements. Back up native work first. It checks six simultaneous device voices across desktop, Android and WASM, pointer/wire previews, object creation, connection and editing during narration, independent Stop, and cleanup. This exercises the assistant/MCP execution path without model calls. The Android 50-document recovered arrangement remains a known low-memory stress failure; passing the smaller concurrent test does not establish that larger-workspace limit.

### Session timing in Pure Data

Open [the session monitor](patches/emidi-session.pd) in an embedding app such as Visible Dave.
Connect `[r emidi-session]` to `[route clock cue offline]`. Start the patch to load it.
The host application supplies the following messages even when music is stopped.

- `clock days seconds milliseconds offset_ms rtt_ms` reports synchronized host time at up to 25 Hz. Seconds are within the day and milliseconds within the second.
- `cue value_lo value_hi schema_lo schema_hi rev0 rev1 rev2 rev3 days seconds milliseconds` carries the latest due application selection and its scheduled host time. Integer fields use least-significant 16-bit words first to preserve precision in Pd. A newly loaded patch gets the retained selection once. Visible Dave uses schema VDV1 and sends the page ID in the first field, including 1 for Demo and 13 for Scan.
- `offline` signals loss of a previously available clock.

This read-only feed uses control-rate delivery. It does not schedule sample-accurate audio or forward opaque scene snapshots. Native embedders call `NativeHost::update_session` and web embedders call `session_feed::update_browser` for the primary editor. Pass the current sample with its latest due cue on each poll and `None` on disconnect.
