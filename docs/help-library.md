# Sidebar help library

The sidebar has one Help section with collapsible Pure Data, Cyclone and ELSE folders, followed by alphabetical subfolders. Existing host manifests using `ELSE / Help / ...` or `Cyclone / Help / ...` are grouped into the same hierarchy. Help entries retain their upstream filenames.

A searchable GPUI Kit combobox beside the Help heading groups matches under Pure Data, Cyclone and ELSE. It searches filenames, library names, descriptions and the bundled patch text, case-insensitively. Multiple words must all match. Choose a result with the keyboard or pointer to open it immediately; Escape closes the search without opening a patch. Search results use stable catalog IDs, so identical filenames in different libraries remain distinct. Only help supplied by enabled runtime features is indexed. The browser uses a generated, deduplicated text-word index; numeric array sample payloads and audio assets are excluded from that index.

Pure Data reference help is always available, including in custom JavaScript shell applications that embed the workspace. Missing help entries are added by ID, so host-supplied entries do not duplicate them. Tutorial and application example folders remain alongside Help.

## Pure Data

The pinned engine revision `35d40769d4d6130c017c6fddc93ed74c8dabf0f6` supplies all 146 `.pd` documents in `doc/5.reference`, plus seven companion text files. Existing `doc/sound`, audio example and extra abstraction assets retain their directory layout. Help and companion contents remain unchanged.

`scripts/package-library.py` verifies the checkout revision and rejects modified reference files before packaging. It generates `patches/pd-help.json`, the public manifest, and the embedded asset pack. Native hosts mount that pack; browsers send the same assets to the AudioWorklet. No runtime help download is required. Pure Data BSD notices remain in the distribution.

IDs follow `pd-help-FILENAME`, for example `pd-help-osc~-help.pd`. Browser help links use `?help=pd-help-osc~-help.pd`. A unique filename (`?help=osc~-help.pd`) or object name (`?help=osc~`) also works; use the catalog ID if libraries have the same name. Sidebar help selections produce help URLs, while application examples retain `?example=...`. Native/MCP clients select the catalog ID through the host `example` command.

## External libraries

`ext-cyclone` adds 193 Cyclone help patches; `ext-else` adds 643 ELSE help patches. These remain native runtime features. Existing audit descriptions and upstream bytes are preserved. Listing help does not imply every documented object has been implemented.

## Verification and limits

The full standalone WASM engine includes the reviewed ELSE/Cyclone selection
and runtime abstractions, and initializes both vanilla `output~` and ELSE
`out~` audition volume through their receivers. `node scripts/test-help-engine-audio.mjs`
checks actual stereo samples from unchanged Vanilla, ELSE and Cyclone help;
`node scripts/test-help-routes.mjs` checks live AudioWorklet meters and an
advancing all-library sound-on-load queue. Some help patches intentionally
require interaction or unsupported objects; catalog presence is not an audio
pass. Native sound results also do not establish browser/device audibility.

Catalog tests parse all 146 Pure Data references, verify embedded bytes and companion availability, check unique IDs, and assert the shared Help hierarchy. Native checks load oscillator, metro, text, array and slider help patches. Some references need audio input, MIDI hardware, file selection or interaction. The introductory object list also mentions optional externals that this runtime does not implement.

The parser now preserves graph `xlabel`, `ylabel`, `xticks` and `yticks` records through source round trips, allowing unmodified `tabread4~-help.pd` to open. Visual axis-label rendering is not part of this change.

Native example startup acknowledges the synchronous load immediately before
the next editor sync. This prevents a pending replacement from reloading the
example and resetting its audition gain to the saved zero value. Run
`python scripts/test-mcp-audio-start.py --url http://127.0.0.1:PORT/mcp` against
the native shell to check three consecutive bandstop starts and sustained meters.

## Help catalog and metadata

The sidebar **Catalog** hyperlink replaces the patch/dock area with a searchable,
responsive patch catalog. Filter chips select **Examples**, **Tests**, Vanilla, ELSE or Cyclone.
**Examples** contains the 17 bundled example patches and supports the same search,
filters, audition capture and timed **Play results** queue as help patches.
Example metadata starts untested rather than claiming sound or test results.
**Tests** contains Editor demo (`editor-demo.pd`), GOP controls & embedded arrays
(`gop-controls-arrays.pd`), and JavaScript onload / onbang. These original fixtures
are registered before catalog/search construction, and their companion assets
remain embedded independently of the downloaded help library.
Its URL is `?catalog`; opening or refreshing that URL returns to the catalog.
**Play results** creates a shareable playlist link containing the filters,
current help ID, and duration, for example
`?catalog&help=pd-help-osc~-help.pd&play&duration=5&q=osc&library=Vanilla`.
Reloading restores the filtered queue and selected patch. Pausing adds a
`paused` flag so a shared or refreshed paused playlist stays paused.
The duration control defaults to **5s** and offers 1, 2, 3, 4, 5, 15, 30, 60,
120 and 300 seconds in both the catalog and playback toolbar.
Filters select sound behavior and native test status. A card title opens its
original help patch; **Back to Pd** restores the existing editor without loading
a different document. Sidebar patch selection also returns to the editor. The
floating monitor remains available in either view.

`patches/help-metadata.json` is the app-owned metadata file. It contains stable
IDs, names, filenames, descriptions, library, source hash, sound behavior,
evidence, native test scope/status, console message/error counts and diagnostics.
The existing GPUI Kit grouped combobox remains beside the Catalog link. Catalog
search also uses the cached full help-text index; Enter opens the first match.

Sound values are `on_load`, `after_interaction`, `silent` and `unknown`. Nonzero
native render output supports `on_load`; a zero render stays `unknown`, because
it may require interaction, hardware or files. It is not automatically called
silent. Test values are `pass` (verified regression scope), `ok` (clean native
load/render/GOP audit), `fail`, and `not_tested`. Native results do not certify
Android, WASM or all GUI interactions.

Console counts are nonempty captured Pd console lines from the isolated native
load/render audit, including repeated messages. They are not live-session totals
or counts from subsequent interaction tests. `null` means unmeasured and displays
as a dash. Failed checker startup/timeouts keep counts unmeasured. All 146 Vanilla references now have aggregate native audition results, alongside ELSE and Cyclone; see [the complete audit](help-audition-audit.md).

Edit `patches/help-metadata-overrides.json` to retain reviewed descriptions,
sound classifications/evidence and regression test scope/status. Overrides can
mark a clean load as failed; they cannot turn a failed/missing audit into Pass
or OK. Run `python scripts/generate-help-metadata.py` to regenerate the catalog.
`audit-extension-help.py` refreshes metadata automatically after collecting new
console counts. The generator reuses pinned ELSE markdown descriptions when the
local reference checkout exists and retains descriptions without requiring that
checkout on other machines. Upstream help and companion files are never edited.

## Control inventory and interaction tests

Each metadata entry includes `inventory`: total nodes, object boxes, comments,
connections, arrays, canvases, subpatches, nesting depth, interactive candidates,
and counts by Pd record kind and object class. These are static counts from the
original source, including nested subpatches. External abstractions are not
expanded, so their internal controls are not included in that static count.
Messages, number/symbol/list atoms and known GUI controls are candidates;
decoration and meters are not. A candidate count does not certify support.

The catalog displays object, control and connection counts. Filters select
patches with/without controls, captured native console errors/unmeasured counts,
and interaction results separately for native, Android and WASM. Unknown sound
behavior remains unknown until there is evidence. No interaction test is assumed
to have passed just because a patch loads or contains controls.

Use **Tools → Record Interactions**, interact with a patch in Run mode, then
**Stop Recording** and **Copy Interaction Log**. The log records semantic control
messages: target ID, canvas path/index where available, text, selector/values and
elapsed time. Slider drags can produce many events. Recording is opt-in, bounded
to 4,096 events with a dropped-event count, and cleared on document load.
**Clear Interaction Log** clears it explicitly. This is control-message recording,
not a screen-coordinate or general mouse/keyboard recorder. Array drawing, text
editor changes and host scripts sending directly to receivers are not covered.

The same API is available through JavaScript shell commands and MCP on all editor
targets: `controls`, `interact`, `record-interactions` (`true`/`false`),
`interaction-log` and `clear-interactions`. `controls` lists source candidates and
visible runtime GOP controls, with supported actions. Enter a nested subpatch to
discover its runtime GOP controls. `interact` takes JSON such as
`{"id":123,"action":"value","value":0.4}`. Supported actions are bang, toggle,
numeric value and keyboard note/velocity. Unsupported actions return an error;
file pickers, editable text, arrays and menus need dedicated drivers. IDs are
session-local. Reviewed recipes use canvas paths and indices, or an unambiguous
runtime control description, and bind to the original source hash.

Discover controls without exercising them:

```powershell
python scripts/test-help-interactions.py --url http://127.0.0.1:PORT/mcp --id 'else-help-bandstop~-help.pd' --discover --output target/controls.json
```

Capture manual control use and export a `recipe_to_review`:

```powershell
python scripts/test-help-interactions.py --url http://127.0.0.1:PORT/mcp --id 'else-help-bandstop~-help.pd' --record-seconds 30 --output target/recording.json
```

Review those steps before replay: help message boxes can launch dialogs or have
other effects. The runner never automatically clicks every discovered control.
Runtime abstraction frames and unsupported messages are retained in the raw log
and listed as unsupported replay events. Exported manual recipes use a default
250 ms delay; adjust timing and add assertions for the intended behavior.

```powershell
python scripts/test-help-interactions.py --url http://127.0.0.1:PORT/mcp --id 'else-help-bandstop~-help.pd' --recipe patches/help-interaction-recipes/bandstop.json --output target/bandstop-interactions.json
```

The Bandstop recipe isolates its nested output chains, exercises number boxes,
bypass, a nested slider and a clear message, and asserts root GOP volume and
mute/unmute output levels. Reports capture distinct controls exercised, event
count, each step's levels, console lines/errors, recording overflow, timestamps,
platform, source hash and test scope. Console storage is capped at 200 lines;
potential truncation prevents a passing recipe result. Cleanup stops playback,
reloads the example to clear clocks/held notes and restores master volume/mute.

After reviewing a report, place it at
`patches/help-interactions/ID.native.json` (or `.android.json` / `.wasm.json`)
and regenerate metadata. Only reports matching both source hash and platform are
imported. Raw recordings stay separate; compact per-platform summaries are
embedded in the catalog. Manual recording status is `recorded`, not `pass`.
Interaction Pass means its stated semantic dispatch/console/level assertions
passed, not full GUI hit-testing or audible-device validation. Platforms not
tested remain `not_tested`. For remote targets, point the runner at the MCP relay,
use `--workspace remote/BRIDGE_ID` and specify `--platform android` or `wasm`.

## Referenced files

`file_dependencies` records unique input files and abstractions, direct versus
indirect references, missing files, files present but not packaged, dynamic paths,
file-picker requests and write destinations. Details lists each filename, type,
read/write/abstraction usage, resolution status and repository-relative resolved
path; metadata also lists the source files introducing it (`via`). Repeated
references to the same resolved input count once. Output destinations are counted
separately and are not errors merely because they do not exist yet.

The scan examines executable object/message records, not filenames mentioned in
comments. It follows resolved `.pd` abstractions with cycle detection and a depth
limit, and records whether the closure was truncated. It respects literal declared
paths and the native host's asset search roots. `bundled` is checked against the
packaged Pure Data asset manifest, extension-help provenance and reviewed native
abstraction manifests; existence in the checkout alone is `not_bundled`.
Absolute user paths are labelled `external` without probing the user's files.
`$` substitutions stay `dynamic`; network references are labelled `remote`.

Files filters select references, no detected references, missing files, files not
bundled, or dynamic paths/dialogs. These are static candidates, including conditional
or unused examples, not a claim that all are required during every playback.
Computed JavaScript paths, arbitrary extension-defined protocols and runtime file
choices cannot be resolved by this scan. The file count excludes unresolved dynamic
and remote references, which remain listed separately. Native extension assets do
not imply those extensions are available in WASM.

## Playing filtered help in order

Choose a duration in the catalog header and click **Play results** to audition
the current filtered results in catalog order. Clicking a help card starts at
that result. The catalog header becomes a patch toolbar with **Back to Catalog**,
**Previous**, **Next**, **Play/Pause**, duration, position, filename and remaining
time. The filtered queue is captured when playback starts; unrelated examples
are not inserted into it. Previous/Next preserve the paused/playing state.

The default duration is 5 seconds per patch; the menu offers 1, 2, 3, 4, 5, 15,
30, 60, 120 and 300 seconds. Changing duration restarts the current patch's timer. Time starts
after the patch finishes loading. Pause stops DSP and freezes remaining time;
Play resumes the loaded patch. At the end of the queue DSP stops, and Play starts
the queue again from the first result. Load failures pause playback with an error.
Auditioning opens the original patch and enables DSP; patches needing interaction,
files or hardware still need those inputs.

**Back to Help** stops playback and restores the catalog with its filters and
search intact. An already queued load is stopped when it arrives, preventing late
audio after returning. Selecting another sidebar example or opening a different
document leaves the help sequence. The floating monitor remains available.

The shared `help` control command accepts JSON with `action`:
`state`, `filter`, `catalog`, `open`, `next`, `previous`, `play`, `pause`, `back`
or `duration`. `filter` accepts the catalog filter field names and `query`; `open`
takes a filtered result `id`; `duration` takes `seconds` (1–3600). State includes
the filtered results, captured queue, index, current item, elapsed time, loading,
playing, completion and error. This is available through MCP/remote bridges and
the JavaScript shell workspace `command` binding. Example:

```json
{"action":"filter","library":"Vanilla","query":"osc~"}
```

Run `python scripts/test-help-playback.py --url http://127.0.0.1:PORT/mcp`
against a mounted shell to verify filtered order, manual navigation, pause/resume,
timer advancement, end-of-queue stopping and cancellation of late loads. Remote
targets use `--workspace remote/BRIDGE_ID`.

## Automatic audition evidence

Timed Help playback now records stereo PCM16 WAV audio, console lines and counts,
and manual control messages for each patch. Results are saved before advancing
to the next result and immediately update the catalog's sound and audition-test
filters. Returning to the catalog or skipping a patch saves an incomplete attempt;
it does not certify that a silent patch never makes sound. A completed result is
retained when a later incomplete attempt would otherwise replace it.

Sound is `on_load` when captured signal exceeds 0.0001 before any recorded manual
control message, `after_interaction` when signal first appears after one, and
`no_sound_observed` when a completed audition contains measured frames but no
signal above that threshold. `unknown` means no adequate measurement. This
describes observed timing, not proof of causality. A zero-output patch requiring
unexercised controls, input devices or MIDI is not automatically labelled
`silent`. Native, Android and WASM evidence stays separate.

An audition Pass means its timed audio capture had finite samples, no captured
console errors, no console overflow and no structural patch modifications. It is
not complete object/GUI testing. Errors mark Fail; interruptions mark Incomplete.
The visible console still keeps 200 lines, while capture retains up to 10,000
lines and continues counting messages/errors after that limit. Overflow prevents
Pass. Manual clearing of the visible console does not clear capture evidence.

Audio is taken from the Pd output before the floating monitor's master volume
and mute. This permits measuring a patch while the monitor is muted; it does not
test speakers or device audibility. WAV recording is capped at 300 seconds while
signal metrics continue for the whole audition. Longer recordings explicitly
report truncation. Capturing does not click help controls automatically.

Native results and WAVs persist in the application's `gpui-pd/help-auditions`
data directory (Android uses host storage). Development hosts can set
`GPUI_PD_HELP_RESULTS_DIR` to choose a directory and
`GPUI_PD_HELP_METADATA_FILE` to update the app-owned source metadata file too.
The running development app uses `target/help-auditions` for artifacts and
`patches/help-metadata.json` for summaries. Captured audio is not added to shipped
patch assets. `generate-help-metadata.py` imports matching reports from
`target/help-auditions` or `patches/help-auditions` and retains source-matched
summaries. Published applications restore persistent overlays without rebuilding.

Browsers store raw reports and WAV Blobs in IndexedDB (`gpui-pd-help-auditions`)
and compact metadata in local storage. Storage errors are reported rather than
silently claiming a save. Source hashes guard against applying results to changed
help files. Details shows the latest platform's audition status, message/error
counts and audio location. The toolbar reports whether the latest result saved.

Run `python scripts/test-help-capture.py --url http://127.0.0.1:PORT/mcp` with the
development metadata/result paths configured to verify a sounding oscillator,
a silent control patch, a missing-object failure, and companion audio triggered
by a recorded manual bang. The test checks actual WAV files and metadata/filter
updates. `node --test scripts/test-help-audio.mjs` checks the browser capture format
and classifications; this does not substitute for a browser/device playback test.

The standalone app is titled **gpui-pd** and opens a random help result. The shell
app lives in `scripts/help-browser`; its manifest explicitly opts into window
branding and random startup so embedding applications keep their own identity.
Browser example deep links still take priority over random startup. The redundant
filename/description strip and bottom editing-instructions label are removed.

The complete baseline audit covers all 982 help patches, including Vanilla. Reproduce it with `cargo build --example audit-help --features native-host,ext-else,ext-cyclone,media-gstreamer`, then `python scripts/audit-all-help.py`. It paces three seconds of real DSP time per patch, stores WAV/console evidence, records failures, and regenerates metadata. Run `python scripts/report-help-audit.py` for the checked results table and failure list.

The Help card list uses a persistent scroll handle, so Back to Help restores its previous viewport. The shared Help control API exposes `catalog_scroll` in state and accepts `{"action":"scroll","y":1200}` for automated navigation checks.

ELSE headers now preserve the original colored canvas layers under transparent graph borders, use upstream font styles and centered label line heights, and suppress unnamed `graph` titles just as Pd does. Source help files remain unchanged.
