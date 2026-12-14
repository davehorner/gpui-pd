# Permissive ELSE extension support

Build the native tutorial shell with:

```powershell
cargo build --features shell-bindings,ext-else --bin gpui-pd-shell
target/debug/gpui-pd-shell dev -d ../Live-Electronics-Tutorial/app
```

`ext-else` is opt-in for native hosts. The full standalone browser build uses
`scripts/build-engine.py --extensions all` to compile the same reviewed source
adapters and runtime abstractions into its AudioWorklet engine. The minimal
engine build remains vanilla; GStreamer is not part of the WASM build.

## Source and licensing boundary

The explicit allowlist contains 658 files (324 C sources, 184 abstractions, 108 headers, 41 C++ implementation files and one C++ Pd wrapper), combining ELSE v1.0-rc1 with reviewed files from revision
`5ccb4d0b0771473c14f8d0f0ec39b1487c13eb4c`.
Each source is pinned by SHA-256 in
`crates/pd-engine-sys/vendor/else/manifest.json` with the license basis and original WTFPL, BSD or public-domain notices
recorded per file. Run `python scripts/generate-else.py` to verify
the allowlist, source hashes and restricted-license markers.

`wt2d~` is pinned separately to `2ae1fe17a822a61b78ea4f6fe57080201692f96a`.
The generated build copy corrects rectangular-grid indexing and its `n` message
signature; the reviewed upstream source remains unchanged. The embedded
`slider2d` implementation supports coordinate lists, silent `set`, reversed
ranges, drag/jump input and live crosshair feedback without Tcl/Tk or Lua.
`circle` shares that input/state bridge and adds circular clipping, separate
inside/outside colors, and Cartesian/polar display modes. Both controls expose
pointer interactions through MCP. Runtime snapshots preserve valid UTF-8 and
escape legacy Latin-1 symbol bytes, including `graph~`'s invisible array names.
`sfload` is available with `ext-else` even without GStreamer, using Pd's own
WAV/AIFF/CAF/NeXT file readers. The optional native GStreamer decoder adds its
supported compressed formats. Loading is synchronous; network download and
background loading are not provided by this compatibility implementation.
With runtime help enabled, lessons referencing missing `voice.wav` or
`stereo.wav` resolve those shared companions lazily from the verified ELSE
runtime pack. Existing files beside the lesson take precedence. This does not
rewrite lesson patches or bundle help/media into downstream applications.
The legacy `f2s~` and `float2sig~` build copies use an independent MIT
multichannel ramp implementation, allowing `voices~` lists to drive polyphonic
oscillators. Regression checks cover channel independence and file/slider
feedback on the native and browser engines:

```powershell
cargo test -p pd-runtime --features native,ext-else,ext-cyclone --test wt2d
node scripts/test-wt2d-engine.mjs
```

GPL-derived `fdn.rev~`, `pluck~`, `click`, and `separate` implementations are
excluded. Independently authored MIT compatibility implementations replace
them. Reverb uses Pd's BSD `rev3~`; pluck uses a separate Karplus–Strong
implementation. These are functional substitutes, not acoustically identical.
The mono `play.file~` substitute uses vanilla `readsf~`. `click` handles explicit
messages rather than intercepting parent-canvas properties. No original
restricted helper sources, FFmpeg, Lua, or aubio are included.

Stock Pd abstractions, `sigmund~` and `stdout` retain Pd's BSD licensing.
Rust dependencies with alternative license expressions use their permissive
options (Apache-2.0 for `self_cell`, MIT for `r-efi`).

The tutorial app reads the existing `Examples/Part.01-The.Basics/` repository
files directly through the shell filesystem capability. It passes local patch
and companion bytes to the editor, preserving their relative paths. Lesson
content stays in its own repository under CC BY-NC-ND 4.0 and is not included
in the Pd crates. Required companions must exist locally beside their patches.

## Validation and limits

The native engine smoke check loaded all 78 Part 1 patches and rendered finite
audio for each; 20 produced audio from their saved settings. Silent educational
patches require their controls or input. This is a load/render check, not proof
that every interactive lesson has complete UI parity.

The intentional DSP-loop lesson remains an engine exception. Embedded `[pd~]`
now runs an isolated child instance; see [child hosting](pd-child.md). Dedicated audio tests cover namespaced ELSE
oscillators/output gain, keyboard note-on/off, and the pluck substitute.

The editor supports Part 1 GIF pictures, playable keyboard keys, legacy text
encoding, and template/scalar preservation with static numeric filled polygons.
Advanced data-structure drawing and every custom ELSE GUI are not implemented.

```powershell
cargo test -p pd-runtime --features native,ext-else --test ext_else
cargo test --features shell-bindings,ext-else --lib
cargo run -p pd-runtime --features native,ext-else --example check-pd-library -- path/to/lesson.pd
```

## Interactive GUI validation

The native shell was exercised with the earlier lesson fixtures:

- `8.[retune].pd`: keyboard glissando, note release, and changing pitch display.
- `4.Quartic.[gain~].[out~].pd`: draggable gain, mute bang and DSP toggle.
- `6.VU-Clipping.pd`: amplitude drag, clipped waveform, mono/stereo RMS and peak meters.
- `1.Aliasing.Foldover.pd`: original GIF and message-driven alias display (40 kHz becomes 8 kHz at 48 kHz sampling).

GOP snapshots now follow live label, color, size and array changes; unchanged snapshots are suppressed. Runtime IDs for dynamically replaced canvases are reclaimed. Keyboard drags send velocity and glissando note-off/on messages; release outside the canvas also sends note-off. Nested VU controls show their scales. The native toolbar follows Pd's actual DSP state, and Play resumes DSP after a patch toggles it off.

Eleven native ELSE integration tests cover these signal/control paths. The full library check now parses every runtime GOP and reads live arrays, in addition to loading/rendering all 78 patches:

```powershell
cargo build -p pd-runtime --features native,ext-else --example check-pd-library
python scripts/check-pd-library.py path/to/tutorial/Examples/Part.01-The.Basics --engine target/debug/examples/check-pd-library.exe --report target/tutorial-report.json
```

This does not implement every GUI in the complete ELSE distribution; the tested scope is Part 1 of the pinned tutorial.

## Current repository tree

The app reads the repository tree directly using `app/library.js`; there is no
ZIP import, content preparation or network step. Restart the app to refresh the
catalog after changing lesson contents. Only Part 1 filesystem read access is granted.

The current tree contains 89 `.pd` files. All 89 pass load/render/GOP/array
checks; 87 currently report no Pd errors. The remaining cases are the intentional
DSP feedback loop; `pd~` now has an embedded child-instance adapter. No ELSE object
dependencies remain missing in this tree. This is not complete interactive
compatibility validation for every lesson.

The tutorial app supplies `bubul.wav` to the five lesson paths referring to
`bubul.mp3`, preserving the original patches. Pd detects the WAV header;
a native playback check produces nonzero audio without errors.

## Scope and spectrum displays

`scope~` exposes its completed capture buffers to the embedded renderer without
requiring a Tcl/Tk window. Left-input time plots, right-input rotated time plots,
and two-input XY plots use the upstream capture modes. The editor reads these
buffers as display data rather than editable arrays.

`spectrograph~` uses the upstream abstraction's FFT and graph-on-parent array;
the editor displays its live spectrum through the existing nested-array path.
Eleven native ELSE integration tests now include finite, nonzero captures for both
displays, all three scope input modes, and a spectrum peak that moves after a
frequency change. These checks validate the native engine and editor data path;
Android device and browser interaction have not been retested for this change.

## Shared help dependencies

The modern `imp~` alias and multichannel `white~`/`brown~` generators are
included. Noise uses the independent MIT seeded random helper, so explicit
seeds are repeatable within this engine but do not reproduce the excluded
upstream generator's exact sample sequence. Tests verify nonzero finite output,
channel independence, repeatable seeds, and impulse frequency.

Signal `rescale~` and `dust~` are included with tests for configured input ranges,
seeded pulse output and zero-density silence. Full help-library parsing now
preserves escaped trailing spaces and recognizes empty-message width metadata;
help bytes remain untouched. Use `python scripts/check-extension-help.py` to
verify all upstream help and companion assets against their source hashes.

## Bandlimited oscillator, envelope and filter

`bl.saw~`, `adsr~` and `resonant~` use reviewed upstream implementations.
The elliptic BLEP helper is an ELSE C port of Signalsmith Audio's MIT-licensed
elliptic-blep, with its original notice retained in
`vendor/else/LICENSE-SIGNALSMITH-MIT.txt`. No GPL dependency is added.
Tests verify saw fundamental frequency, finite output and harmonic behavior,
ADSR sustain/release, and resonant-filter DC rejection/bypass.

`randpulse~` uses the reviewed upstream multichannel implementation with the
independent seeded random helper. Tests verify repeatability, finite range and
configured duty width. Source/tool names are chapter-neutral: `vendor/else`,
`generate-else.py`, `check-pd-library`, and the `ext_else` test target.

`above~` uses the pinned modern multichannel implementation; `zerocross~` is
also included. Their original help patches load without missing-class or
multichannel errors. A runtime test checks independent crossing impulses on
two channels.

The control-rate `above` abstraction is embedded unchanged alongside `above~`.
It emits bangs only when the input crosses its threshold.

`sendmidi` and `abs.pd~` are embedded upstream abstractions. `sendmidi`
forwards Pd MIDI input messages. `abs.pd~` uses the embedded `pd~` child-instance
adapter. Its Start command and stereo audio are tested natively. This does not
provide OS process isolation; see [limits and validation](pd-child.md).

The original `abs.pd~` test patch also needs `midi.in`; its MIDI input helpers,
`insert`, and `sysrt.in` are included from the reviewed modern pin.

## Help compatibility adapters

The embedded `display` uses an independent MIT vanilla cnv/GOP abstraction and
host helper. It preserves message pass-through and live text, geometry and
colors. Modern creation options (`-fontsize`, `-hidesel`, color flags) and saved
positional arguments no longer enter the old abstraction's numeric `unpack`.
Fixed-width truncation and timed flashing are supported. The light Pd palette
and white-canvas transparency approximation are used; Lua property dialogs and
full theme/alpha parity are not implemented. The original vendored abstraction
and every help file remain unchanged; hosts mount the adapter in its place.

Modern `sine~` and `impulse~` support multichannel input. `lowpass~`, `bicoeff2`,
and `rand.f~` are included from the reviewed pin. A generated `rand.f~` adapter
replaces integer bound parsing/swapping with float operations; tests cover
fractional random bounds. The pinned upstream source remains unchanged. This
small bound-conversion fix is a candidate for an upstream report.

`add~` uses the pinned upstream multichannel accumulator. Tests cover default
and initial values, silent `set`, bang reset, and independent channel sums.

`player~` is available with the optional `media-gstreamer` feature. It uses
the pinned original abstraction and `tabplayer~`, with a generated GStreamer
soundfiler adapter; no FFmpeg dependency is imported. See
[media setup and tested behavior](media-gstreamer.md).

## Synth helper compatibility

The curated native selection includes `suspedal`, `voices`, `bl.vsaw~`,
`envgen~`, `mono~`, `gatenorm~`, `randpulse2~`, `timed.gate~`, `lag~`,
`smooth~`, `asr~`, `adsr.m~` and `plate.rev~`, with reviewed companion
abstractions. Imported source and help files retain their pinned bytes.

The generated `vu~` adapter accepts multichannel input. Its RMS output measures
mean channel power, and its peak output reports the largest channel magnitude.
Opposite-phase channels do not cancel. It retains the upstream window/hop and
dBFS outlets. This is one aggregate meter, not one outlet per channel.

Help patches also reference other modules; a class being available does not
certify every related module or the complete GUI of a help patch. The optional
ELSE selection remains native-only; Android device interaction is unverified.

Validation includes 46 ELSE integration tests, 50 runtime tests,
23 Cyclone tests and five embedded-child tests pass. The 923 upstream help
assets still match their pinned hashes. `vu~-help.pd` and `asr~-help.pd`
load/render without captured Pd errors; other help entries can still require
additional related modules.

`canvas.setname` uses the newer pinned implementation with a message inlet and
live `name`, `depth` and `mode` methods. This supports module patches that wire
configuration messages into it, including `crush.m~`; the older no-inlet class
rejected those connections. Tests verify rebinding and the original crush
module's load/render behavior.

`args` uses the newer pinned implementation's bounds check before inspecting
the next flag atom. The older implementation could inspect `av[ac]` and crash
when loading player help, depending on adjacent heap contents. Regression checks
exercise final symbols/empty flags and repeatedly replace a live document with
the unchanged player help patch.

## Frequency-ranked help pass

Prioritize each missing class by the number of distinct help patches that
reference it. The curated batch adds `biplot`, `meter4~`, `meter8~`, `nlist` and
its data helpers, `midi`, `drive~`, `lastvalue`, `trighold~`, `tabgen`, `fader~`,
`bandpass~`, `highpass~`, `metronome`, `formlet~`, `randpulse`, `rampnoise~`,
`ffdelay~`, `resonator~` and `sign`. Tests cover channel meters, transfer curves,
trigger latching, window-array generation, nested-list data/embedded restoration,
MIDI byte recording/dumping and clock start/stop. Legacy nested-list/MIDI Tcl
text windows are not native editor views and are not claimed as implemented.

Generated adapters resolve the reserved `#C` symbol in the selected Pd instance
for embedded nested lists and guard the legacy directory helper against missing
parent separators, overlapping path formatting, short extension comparisons and
excess directory entries. Vendored source and help hashes remain unchanged.

The next frequency tier adds JSON `dict` storage and access helpers (with the
original MIT cJSON notice), `oscbank~`/`resonbank~` and their unit abstractions,
`sequencer`, `pulse`, `fbsine~`, `glide2~` and `xselect.mc~`. Tests verify JSON
key reads, sequencer stepping/wrap, and oscillator-bank audio plus live amplitude
updates. Dictionary and nested-list text windows still require native host UI
work; these additions provide the underlying data/message behavior.

`allpass.2nd~` (including `-bw`) and `allpass.filt~` use the pinned modern
multichannel sources. Audio tests check magnitude preservation, phase change
and live bypass at configured frequency/resonance values.

The allpass help companion `phaser~` and its `xfade.mc~` dependency are included.
Tests exercise stereo crossfade endpoints and render the unchanged phaser
abstraction alongside the allpass magnitude/phase/bypass checks.

## Canvas observers in the embedded native editor

Independent MIT host adapters in `pd-engine-sys/src/else/canvas.c` implement
`canvas.name`, `canvas.pos`, `canvas.gop`, `canvas.bounds`, `canvas.vis`,
`canvas.active`, `canvas.mouse`, and `mouse`, including `else/` names. Existing
upstream `canvas.edit` and `canvas.setname` remain in use. Help files are unchanged.

The native editor forwards actual viewport prepaint bounds, selected canvas,
window activation, edit mode, pointer down/motion/up and scroll events. Geometry
uses the visible viewport, so scrolling the patch does not move its reported
window bounds. Canvas mouse positions use Pd patch coordinates and respect zoom;
`mouse` positions include the host window origin. Wheel deltas are GPUI pixel
deltas. Touch that the host maps to pointer events uses the same path.

- `canvas.name` supports parent depth, live float depth changes, and `-env`.
  Queried window symbols are bound to their actual Pd canvases for dynamic
  messages, and released when their observers close.
- `canvas.pos` and `canvas.gop` query the selected Pd canvas fields, including
  parent depth and seven-value GOP geometry.
- `canvas.bounds` reports viewport edges; `canvas.vis` tracks the selected
  embedded canvas; `canvas.active` tracks host focus, including `-name` output.
- `canvas.mouse` supports zero/reset, parent-relative position mode, and the
  third argument enabling output in edit mode. The default suppresses edit-mode
  pointer output. `mouse` provides click, x/y and vertical/horizontal wheel
  outlets for forwarded pointer events in the current engine instance.

These adapters use embedded GPUI views, not additional Tcl/Tk windows. They do
not install an operating-system-wide mouse hook or observe input outside the
hosted Pd canvas. Visibility/focus reflect reports from the mounted editor;
hosts that hide a component without rendering it must report its hidden state.
`canvas.active -name` outputs the focused canvas symbol; dynamic messages to an
unobserved child canvas require a `canvas.name` observer to establish its alias.
The extended ELSE runtime remains native-only; this is not a claim of browser
ELSE support or Android device validation.

All nine original canvas help patches plus `mouse-help.pd` pass native
load/render/GOP checks without captured Pd errors. The 50-test ELSE suite
includes query/depth/GOP tests, window alias messages, focus/visibility/bounds,
edit mode, mouse offset/reset/wheel, engine-instance isolation and cleanup.
A real desktop click was also verified through the host to its patch outlets.

## Math and signal compatibility batch

The permissive selection adds 51 pinned upstream sources covering rounding and
coordinate conversions, integer/list helpers, slew and gate timing, state-variable
and low/high-pass filters, resonators, folding, matrix routing, and phase/trigger
utilities. No upstream help files were changed. The generated adapter corrects
`slew2~`'s float-constructor signature so its independent rise/fall arguments are
received correctly on Windows. Native regressions check negative rounding lists,
actual DSP samples, asymmetric slew rates and gate delay/reset timing.

## Routing, tables and random sources

An additional 31 pinned permissive sources add crossfade routing, multichannel
spread/rotation, table readers, FM/PM voices, convolution/filter-delay helpers,
and pink/gray/velvet noise and random-selection controls. They use the existing
reviewed buffer helper and independently authored random interface. The latter
now includes a portable 32-bit leading-zero count. Tests verify live gate routing
and closed silence, saved-array sample playback, and repeatable finite seeded
pink-noise output. The independent generator does not claim upstream-identical
random sequences. This extension selection remains native-only.

## Usage-ranked delay and timing pass

Named `del.in~`/`del.out~` delays, formant/packet/PAF/pimp voices and `lfnoise~`
join the permissive selection, with upstream timing/conversion abstractions
including `bpm`, `stepnoise`, `metronome~`, and gate timing helpers. Shared delay
structures are pinned with their original helper header. The generated packet
adapter isolates its exported phase helper from the formant implementation.
Native tests check actual named-delay audio; availability of a containing help
patch is still determined by the full compatibility audit.

## Arpeggiator and arp

`else/arpeggiator` and its upstream `else/arp` alias now embed the original
permissive abstractions. Their dependency closure includes `makenote2`, `delete`
and `pipe2`. The older `tempo.pd` is replaced by the pinned modern `tempo` C
implementation, supporting the arpeggiator's multiplier flags and external clock.
No help patch is edited. Native regressions cover both names, held-note output,
note-offs, stopping, internal clocking, external bangs, and random selection.
The arpeggiator help patch passes the native load/render/GOP audit. These engine
extensions are also included in the full WASM AudioWorklet build.

## Argument help companion and running average

The unchanged upstream `args-example.pd` companion is exposed in the engine
ELSE namespace so `[else/args-example ...]` resolves without help edits. A
regression checks that its output reports the supplied creation arguments.
`else/avg` uses the original vanilla-Pd abstraction: a running arithmetic mean
and input count, reset by `clear`. Its creation argument is not a moving-window
size in this upstream version. Tests verify the mean, count and reset behavior.

`else/list.harm` now uses the pinned upstream abstraction and the existing
`list.inc`, `var` and `op` dependencies. A native regression checks saved
creation arguments, bang output, list updates, fractional harmonic spacing and
switching to subharmonics. Upstream help and abstraction bytes are unchanged.

`chrono` and `else/chrono` now resolve the original upstream timer/stopwatch
abstraction with its `bangdiv` dependency. Native regressions cover the namespaced
and bare timer creation forms and countdown completion. The generated `list.inc`
adapter explicitly selects addition for its arithmetic progression: the newer
`op` defaults to comparison. Original abstraction and help files remain pinned
and unchanged; fractional harmonic and subharmonic output is tested numerically.

## Usage-ranked gate, filter and oscillator pass

The missing clone dependencies `gatemin.unit` and `gaterelease.unit` are now
embedded unchanged. The permissive selection adds current `pan~`, `bandstop~`,
`cusp~`, `moog~` and `cosine~` implementations and upgrades the older `pimp~`
implementation to the pinned modern source. Control abstractions include
`lfnoise`, `randpulse2`, `slew`, `slew2` and `combine`. Native tests check
panning gain/silence, center-frequency rejection versus bypass, and real audio
through the clone-based gate helpers. Original help/source files are pinned;
the generated compatibility adapters remain separate.

## Usage-ranked banks and synthesis pass

The selection adds `bpbank~`/`resonbank2~` with their original clone units,
`vosim~`, `xmod~`, `comb.filt~`, `lace`, `blip~`, `compress~` and `note.out`.
The MIDI output adapter sends bytes through the embedded libpd host hook;
external-mode byte output is regression-tested, not physical MIDI-device I/O.
The upstream `osc.route` source explicitly states GNU licensing and remains
excluded from this permissive selection. Upstream help remains unchanged.

The same bank dependency pass includes `bp2bank~`/`bp2clone`, `bp2~`,
`xmod2~` and the upstream `send2~` abstraction required by `blip~`. The
regression suite checks actual audio from the second-order bank and blip,
rather than treating class registration alone as completed support.

## Clock, conversion and control-random dependencies

The usage-ranked selection adds `clock`, `rad2deg`, `deg2rad`, `rampnoise`,
`rand.dist`, `saw2~`, `touch.out` and `ptouch.out`. The MIDI adapters route
through libpd host byte hooks rather than standalone OS backends. Native
regressions check numeric angle conversion and external aftertouch bytes.
The SuperCollider-derived upstream `limit~` remains excluded; its related
help is not labeled fully supported. Upstream help remains unchanged.

## Score, pattern and live-processing dependencies

The next usage-ranked set adds `score`, `score2`, `pattern`, `keypress`,
`filter`, `pvoc.live~`, `gran.live~`, `stereo.rev~`, `wavetable~` and
`resonbank~`, plus tempo conversion, brown-noise/LFO and MIDI-output helpers.
The standard libpd byte-hook adapter covers bend/program/control output.
Regression tests verify timed pattern events and cancellation, score2 reading
an unchanged upstream companion score and stopping scheduled notes, numeric
tempo conversion, and wavetable output from saved array samples. Availability
of a class is distinct from complete custom GUI/platform parity; help audit
status retains diagnostics for containing patches that still need work.

The unchanged `speed` and `mono.rev~` companion abstractions complete the
remaining direct references from score and stereo-reverb help. Their containing
help patches are rechecked without rewriting the original examples.

## Drum synthesis and multichannel quantization

The native selection includes the pinned upstream `bassdrum~` implementation,
its `bd~` alias, and the Plaits synthesis engine. Only the CMake-listed Plaits
translation units and their header dependency closure are imported. Mutable
Instruments and wrapper MIT notices, plus any public-domain/unrestricted helper
notices, remain intact. The unrelated GPL `stmlib/ui/event_queue.h` is excluded.
`PLAITS-LICENSE.txt` accompanies the vendored sources; every imported file has a
hash and license basis in the manifest.

C++ is compiled separately with C++17 and the same Pd instance configuration as
the C engine. On MSVC a generated header adapter omits four uninitialized static
specialization declarations rejected as const definitions; their initialized
upstream definitions remain in `algorithms.cc`. Original vendored bytes stay
unchanged. This support remains behind `ext-else` on native targets.

`quantizer~` uses the current pinned upstream multichannel implementation, including
mono step broadcasting and matching per-channel step inputs. Native regressions
measure quantized stereo values, both bass-drum modes through both class names,
and audio from multiple Plaits models. Affected original help patches are re-audited
with recorded WAVs and console output; their source files are not edited.

`quad~` is the pinned upstream multichannel chaotic quadratic-map generator. The native regression checks bare and namespaced construction and independent finite output from a two-frequency `-mc` voice list.

`out~` now uses the pinned 2026 upstream abstraction: each inlet sums its
multichannel input before stereo routing, then uses the multichannel DC blocker.
This fixes the mono `hip~` and outlet-size errors in the original `quad~` help.
The native regression checks actual audio and output mute after this routing.

`pad` / `else/pad` uses the pinned permissive upstream GUI class, rendered by
the embedded editor with its saved dimensions and RGB color. Press, drag and
release produce bottom-origin XY lists and `click 1` / `click 0` through the
original patch wires. A build-only `_gpui_pointer` adapter replaces Tcl mouse
grabbing; vendored source and help remain unchanged. The semantic `interact`
driver accepts `action: "pointer"`, `phase: 0/1/2` (press/move/release), and
pad-local `x`, `y` coordinates in the same bottom-origin system.

`histogram` vendors the unchanged pinned upstream abstraction. It creates its own
array, optionally renames it to the supplied argument (including the parent
patch's `$0`), counts integer inputs and MIDI note-ons, and supports query,
export, import, clear, resize and embedded state through its upstream helpers.
Native regressions check the occurrence/query/export outlets, note-off filtering,
clear/resize/import, and access to a `$0`-named histogram from an external `array sum`.
The generated runtime copy corrects upstream's swapped `size` and `import`
connections; the vendored source and all upstream help stay unchanged.

`rand.f` uses the pinned current control implementation, supporting `-seed`,
`-n`, the runtime `seed` and `n` messages, and reproducible scalar/list output.
It links to the existing independent MIT random interface rather than upstream's
excluded random code. A build-copy correction preserves fractional bounds when
the range is reversed. Regression tests cover the original help's flag forms,
seed replay, output lengths, runtime changes and reversed fractional ranges.

`rand.i` uses the matching current control implementation for `-seed` and `-n`.
The pinned `rand.dev` and `rand.list` abstractions use these scalar/list controls.
Random-family regressions cover list membership, integer deviations, complete
unrepeated permutations, exact weighted cycles, named distribution arrays,
clocked pulse controls, and independent multichannel audio from `rand.f~`,
`rand.i~`, `randpulse~`, and `randpulse2~`.

The independent `pluck~` compatibility voice accepts bangs on its frequency
inlet as well as signal triggers. A bang excites the voice at the next DSP
sample using the current frequency, so the original `t b f` note path in
`rand.hist` help works. `clear` cancels pending excitation and silences the
delay line; frequencies below 1 Hz do not excite it. This remains the independent
MIT voice, with no GPL implementation imported.

The native random-family audition covers all 15 catalogued rand/random help
patches (13 ELSE, Vanilla `random`, Cyclone `rand~`), plus chance, gatenorm and
standalone pluck dependencies. All 15 random patches pass their three-second
audio/console check with zero console errors. All 91 native ELSE integration
tests pass, including the control/audio behaviors above. Run
`python scripts/audit-random-help.py` after building the `audit-help` example
to refresh the metadata and saved WAV/console evidence. This does not certify
every manual interaction or Android/WASM behavior.

The independent `pluck~` voice now has one delay/filter/excitation state per
channel, mono broadcasting for secondary inlets, matched multichannel inputs,
MIDI pitch conversion, velocity lists and forced list mode via `midi_active`.
The `-in` path captures a period of external excitation rather than repeating
one input sample. Negative decay produces negative feedback. The pinned
`voices~`, `pluck.m~` and `pluck.unit` abstractions are included unchanged and
use this independent voice; upstream GPL-derived pluck C code remains excluded.
The final native audition passes all 20 random/dependency help patches, including
the full original `pluck~` and `voices~` help, with zero console errors. Native
regressions also render audible notes from the actual `pluck.m~` module.
