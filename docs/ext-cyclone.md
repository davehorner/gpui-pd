# Cyclone extension support

`ext-cyclone` is an independent opt-in Cargo feature propagated through
`gpui-pd`, `pd-runtime`, and `pd-engine-sys`. It can be enabled together with
`ext-else`; default builds remain vanilla Pd.

The standalone browser build uses `scripts/build-engine.py --extensions all`,
sharing the reviewed native source adapters and companion abstractions. Browser
audition tests render Vanilla oscillator, ELSE sine and Cyclone cycle help and
check real AudioWorklet meter signal. This does not imply that every documented
class, bare alias or interactive example is supported.

```powershell
cargo build --features shell-bindings,ext-else,ext-cyclone --bin gpui-pd-shell
cargo test -p pd-runtime --features native,ext-else,ext-cyclone --test cyclone --test ext_else
python scripts/check-cyclone.py
```

This initial native implementation includes 121 upstream classes, three independent MIT compatibility classes, and the `dsponoff~` abstraction:

- Signals: `cyclone/clip~`, `cyclone/delta~`, `cyclone/minimum~`,
  `cyclone/maximum~`, `cyclone/average~`, `cyclone/lores~`, `cyclone/svf~`,
  `cyclone/snapshot~`, `cyclone/train~`, `cyclone/cartopol~`.
- Controls: `cyclone/split`, `cyclone/minimum`, `cyclone/maximum`,
  `cyclone/peak`, `cyclone/trough`, `cyclone/togedge`, `cyclone/uzi`, `cyclone/prepend`, `cyclone/accum`.
- Upstream `cyclone` metadata/version object and its 12 symbolic operators,
  exposed using `cyclone/` prefixes (for example `cyclone/!-~`).
- `cyclone/dsponoff~`, the upstream GOP DSP-toggle abstraction.

The native editor has **Cyclone / Help** (193 upstream help patches) and,
with `ext-else`, **ELSE / Help** (643 patches). Each is grouped alphabetically.
All help is available as a compatibility checklist, including unimplemented
objects; descriptions show the latest native audit status. See
[the implementation plan](extension-help-plan.md) and
[the generated results](extension-help-audit.md). Six previously selected help
patches remain covered by the editor's clean-load regression test.

Help is downloaded from the separate pinned pd-help release, never embedded.
It is on by default; `help-none` disables it. Documentation is independent of
DSP extension features. Original help files retain their provenance there.
Application-specific
catalogs supplied by hosts such as the tutorial app remain under host control.

Use the explicit `cyclone/` prefix. Registration uses namespaced names and
private setup symbols so neither vanilla classes nor ELSE classes are replaced.
The original source files remain unchanged; the native build generates adapters.
Legacy capitalized class aliases and loading a dynamic library with `declare -lib`
are not implemented. Upstream emits deprecation notices for some classes that
now have vanilla alternatives; those notices are retained.

The selection is pinned to upstream revision
`07808c732ca506bb95fd08db7d74f5164ee65c1c`. All 121 source/header/abstraction files are listed
with SHA-256 hashes in `crates/pd-engine-sys/vendor/cyclone/manifest.json`.
Original copyright notices and the BSD 3-Clause license are retained alongside
the sources. No GPL dependencies are added.

Tests cover class creation, audio clipping/min/max through actual patch wires,
vanilla coexistence, and control routing. The feature currently targets native
engines. The separate Emscripten engine does not yet include this selection;
WASM integration and device validation remain future work. This is a starting
selection, not full Cyclone or Max patch compatibility.

The build namespaces Cyclone's shared magic helpers to avoid ELSE symbol
collisions. Its metadata/operator implementation is upstream code, not a fake
version responder. The standalone Tcl browser-plugin load is disabled in the
embedded host; signal and version behavior is retained. Tests cover snapshot
values, GOP DSP toggling and arithmetic coexistence with vanilla Pd.

The shared math group includes 13 signal and 8 control objects: inverse,
hyperbolic and ordinary trigonometric functions. End-to-end tests compare their
outputs with reference values and verify signal-domain guards. The upstream `loadmess` source identifies an IEM-derived implementation and
is not imported. An independent MIT host implementation supplies its documented
loadbang, deferred output, click, bang and silent `set` behavior.

`train~` and `uzi` retain upstream timing/message behavior. Tests check train
period/duty at audio rate and uzi count ordering, bang count and completion.

`prepend` uses its upstream BSD buffer-growth helper, with private helper
symbols. Tests exercise lists beyond the initial inline buffer, selector
preservation, and a `set` prefix change that produces no immediate output.

`accum` retains its bare name as well as `cyclone/accum`, because its unchanged
upstream help uses both. Tests cover its initial value, cold addition and
multiplication inlets, silent `set`, bang, and float output.

The expanded DSP group includes `count~`, `cycle~`, `triangle~`, `scale~`,
`line~`, raw bitwise operators, `atodb~`, `slide~`, `deltaclip~`, and
`rampsmooth~`; controls include `spray`, `atodb`, and `cartopol`. Tests check
class registration, actual cycle frequency and scale/amplitude conversions.
Raw bitwise modes can deliberately produce nonfinite floating-point bit patterns;
the host does not change those upstream semantics.

`pak` is an independent MIT host implementation: every inlet is hot, typed
float/int/symbol fields retain their values, lists update consecutive fields,
`set` is silent, and bang emits the stored list. Both `cyclone/pak` and bare
`pak` are available because the original help uses both. Its upstream source
identifies an adapted implementation and is not imported in this selection.

`cyclone/active` is an independent MIT focus adapter. Native hosts call
`Engine::editor_focus` with the visible canvas ID and actual window activation;
the embedded editor does this automatically, including subpatch navigation and
OS focus changes. Outputs are emitted only on transitions and are isolated per
engine. Desktop API tests cover root/subpatch and separate-engine isolation;
Android device and browser extension validation are still outstanding.

`gate`, `gate~`, and `selector~` use pinned upstream BSD routing code. Tests
exercise live message and audio selection, including closed state zero.
Generated adapters add the missing `gate~` vector cleanup and correct the
`selector~` cleanup allocation size; the source files remain byte-for-byte pinned.

`buffer~` now uses its unchanged upstream abstraction with the BSD `join`,
`fromsymbol` and `mstosamps~` helpers. `wave~` reads its arrays through the
upstream cybuf helper. Regression tests verify fill, normalize, waveform reading
and clear; separate Tcl/Tk buffer windows are not provided by the host.

`midiformat` and `midiparse` support MIDI message/byte conversion; a native
round-trip test checks note-on and note-off lists. Cyclone has its own pinned
allocation helper, so the feature builds independently of ELSE.

## Conversion and buffer-reader batch

Eighteen additional pinned BSD sources provide `bitsafe~`, `onepole~`, `reson~`,
`sah~`, `index~`, `sampstoms~`, `dbtoa~`, `frameaccum~`, `framedelta~`, `phasewrap~`,
`poltocar~`, `click~`, `lookup~`, `tosymbol`, `unjoin`, `dbtoa`, `bondo`, and `bucket`.
Native regressions check named buffer reads, sample-and-hold/decibel conversion,
and symbol/list output ordering. Cyclone's exported `tanh_new` helper is isolated
in the generated adapter to coexist with ELSE's signal implementation. Original
upstream sources and help bytes remain unchanged.

## Usage-ranked buffer and conversion pass

The help dependency ranking prioritizes `peek~` and `play~`, plus control/signal
`scale`, `poltocar`, `midiflush` and `borax`. Six new pinned BSD sources supply
the missing implementations (the signal `scale~` source was already included).
The generated `peek~` adapter validates its named array before reading its data
pointer; a regression verifies the first write and subsequent read. Additional
tests cover numeric scaling and signal-controlled millisecond playback positions.
The upstream help and original source bytes remain unchanged.

`cyclone/rand~` uses its pinned BSD signal implementation with a separately
authored MIT random interface. The SuperCollider-derived upstream random
helper is not imported. Tests check finite bounded variation and holding the
signal at zero update rate; upstream-identical random sequences are not claimed.

## Usage-ranked control and buffer/DSP batch

Seventeen additional pinned BSD sources add `cycle`, `counter`, `mean`,
`onebang`, `funnel`, control/signal `pong` and `round`, `rdiv`, `allpass~`,
`comb~`, `buffir~`, `delay~`, `avg~`, `peakamp~` and `poke~`. Tests verify
counter wraparound, mean/count/reset, sample-accurate delay and buffer writes
read back through the named buffer. The upstream `listfunnel` source carries
an explicit GPL notice and is excluded from this permissive selection.

The generated counter adapter also exposes bare `counter`: the unchanged
upstream counter help uses both forms. A regression checks its wraparound
sequence; the primary `cyclone/counter` registration remains available.
