# Work identified by the upstream help library

The editor now includes all 643 ELSE and 193 Cyclone upstream help patches from
the pinned revisions, grouped alphabetically under Help > ELSE and Help > Cyclone.
Help > Pure Data also contains 146 vanilla reference patches and seven companion
text files from the pinned engine revision.
Descriptions show the latest native audit result. "Load checked" means the
initial load, short DSP render, GOP serialization and array reads completed
without captured Pd errors. It does not certify every control, subpatch,
message, audio example or supported platform.

The baseline audit found 46 ELSE and 4 Cyclone clean loads, with 150 failures
in parsing or editor loading. The current reader/engine audit finds 363 ELSE
and 104 Cyclone clean loads, with zero early load/check failures across all
836 patches. Many remaining
patches load but require additional classes or interaction support.
See [the generated audit](extension-help-audit.md) for current counts and ranked
missing dependencies; `patches/extensions/audit.json` retains per-patch results.

**Help and companion files must stay byte-for-byte upstream.** The packager
asserts equality between source and bundled hashes. Compatibility belongs in
the parser, engine and host, not edits to the help files.

## Completed parser and shared-dependency work

- Preserve Cyclone object-owned `#C` records, including `#C restore`, with the
  owning object. Serialization and live-edit fragments retain the data; object
  and wire indices are unchanged. Native fragment creation isolates the `#C`
  binding as it already does for `#A` data.
- Preserve inline `#N struct` declarations after their owning canvas header.
- Keep escaped trailing spaces intact so blank-symbol messages do not swallow
  the following record; parse width metadata before message coordinates so an
  empty `#X msg 154 448, f 7` is valid.
- Include upstream Cyclone metadata/operators, `snapshot~`, and the GOP DSP-toggle
  abstraction, plus the shared 20-object math group. Shared helper symbols are private so ELSE and vanilla coexist.
- Include upstream ELSE `imp~`, `white~`, and `brown~`, with independent MIT
  random/magic helpers, plus signal `rescale~` and `dust~`. Exact upstream random sequences are not claimed.
- Include upstream ELSE `bl.saw~`, `adsr~` and `resonant~`, with the Signalsmith
  MIT notice retained for the elliptic BLEP helper. Add Cyclone `train~`/`uzi`
  with audio-rate duty/period and message-ordering regression tests.
- Add Cyclone `prepend` and its BSD growth helper, plus ELSE `randpulse~` with
  the independent seeded random helper. Test long-list growth, dynamic prefix
  changes and pulse-width timing.
- Use chapter-neutral filenames, symbols, documentation and source directories.
  `check-pd-library` can run with any native extension selection.
- Report possible unterminated object records in the original upstream source.
  The reader recognizes a following explicit Pd record as the end of an
  unterminated object line. It does not split multiline comments or embedded
  data. This is reader compatibility; no help bytes are rewritten.

## Remaining order of work

1. **Reader/editor regression coverage.** Keep all 836 upstream help patches
   passing early load/render/GOP checks. Object-line recovery remains bounded;
   escaped whitespace, empty messages and embedded data have dedicated tests.
   Retain original help bytes and make compatibility changes in code only.
2. **High-impact remaining dependencies.** Follow the regenerated ranking:
   ELSE players, remaining oscillator/filter/envelope families and random sources;
   Cyclone `loadmess`, remaining clocks and buffer helpers. Review
   source licenses and dependencies before adding each group.
3. **Exercise interactions.** Test messages and cold inlets, numeric/list/symbol
   feedback, text editors, presets, GOP controls and arrays. Audible examples
   need actual playback tests; silent control examples need expected outputs.
4. **Media and custom GUIs.** Track unavailable file codecs, optional soundfonts,
   complex data structures, and 3D/specialized GUI objects separately from DSP.
5. **Platform parity.** Extend the Emscripten engine and validate the same cases
   in the browser and on Android. Current audit results are native only.

## Reproduce

```powershell
python scripts/package-extension-help.py
python scripts/check-extension-help.py
cargo build -p pd-runtime --features native,ext-else,ext-cyclone --example check-pd-library
python scripts/audit-extension-help.py
cargo test --features native-host,ext-else,ext-cyclone --lib
```

Packaging uses the pinned local reference checkouts. The audit launches each
patch in its own process with a timeout, preserving a crash/hang as a failure.
Original help and companion bytes are unchanged, with source hashes in
`patches/extensions/provenance.json`. Tutorial material and engine source code
are not imported by the help packager. Optional soundfonts and Tcl helpers are
listed as exclusions; this avoids bundling unreviewed third-party assets or
implying those features work. The optional native help assets total about 22 MB
before compression; default builds do not embed either help library.

## Latest shared-dependency pass

The modern display adapter removes the common `unpack` type mismatches. Modern
multichannel sine/impulse and additional random/filter classes are included.
Cyclone now has the initial signal routing, clock/oscillator, conversion and
smoothing group, plus independent MIT `loadmess`, `pak`, and native `active`
implementations. That earlier audit had 180 ELSE and 46 Cyclone clean loads,
zero checker failures and finite render output across all 836 patches.

The remaining `selector~` help dependency is `cyclone/pink~`. Its upstream source
identifies SuperCollider-derived code, so it is not imported under the root BSD
label. A permissive independent implementation or separately reviewed source is
needed. Player/buffer families, remaining multichannel operators and custom GUI
work remain on the generated dependency list.

## Frequency-ranked native batches

The missing-class counts are per distinct help patch. The latest batches cover
the previous highest-frequency classes (eight or more references), then the
seven-reference tier, including JSON/nested-list data, banks, sequencers,
multichannel meters, filters/delays, buffers and MIDI conversion. The next tier
starts at six affected patches; consult the generated ranking rather than
preserving a stale manual order. Failed wire connections now count as audit
errors even when Pd omits its usual `error:` prefix.

Native regressions cover 46 ELSE cases and 23 Cyclone cases; player-family tests
retain the known granular/multichannel playback failure rather than treating
clean object creation as proof of audible playback. Help remains unchanged.

## Canvas helper pass

The nine `canvas.*` help patches and `mouse-help.pd` now pass the isolated native
checker. Missing canvas helpers are independent MIT adapters connected to the
embedded editor's actual geometry, focus, visibility and pointer state. Query,
parent-depth, zero/reset, edit-mode, wheel and cross-instance tests pass. See
[canvas behavior and host boundaries](ext-else.md#canvas-observers-in-the-embedded-native-editor).

## Math, signal and buffer-reader coverage pass

The latest audit reaches **246/643 ELSE** and **72/193 Cyclone** clean native
help loads: **318/836 (38.0%)**, up from 234/836 (28.0%). All 836 patches
complete the load/render/GOP check, and none of the previously clean patches
regressed. This adds 51 ELSE and 18 Cyclone pinned upstream sources, retaining
the permissive allowlists and unchanged upstream help. Eighty extension
integration tests pass, including new numeric/list, buffer-read and DSP timing
checks; a separate regression covers stale runtime directories after forced
closes. The default audit timeout is now 30 seconds for media-heavy examples.
These figures remain native load/render coverage, not full interactive parity.

## Routing, table and random-source follow-up

The next 31-source ELSE pass raises clean native help coverage to **267/643
ELSE** and **72/193 Cyclone**, or **339/836 (40.6%)** overall. This is 21 more
clean help patches, with zero load/check failures and no previously clean patch
regressions. All 83 extension integration tests pass. The complete audit was
rerun against unchanged upstream help; interactive and browser extension parity
remain separate work.

## Usage-ranked delay and buffer pass

The next pass follows affected-help frequency, adding named delays, timing
abstractions and shared oscillator dependencies in ELSE, plus Cyclone buffer
read/play and conversion helpers. The complete audit now reports **274/643 ELSE**
and **82/193 Cyclone**, or **356/836 (42.6%)** clean native loads. There are no
load/check failures or regressions from the previous clean set. All 86 extension
integration tests pass, including first-access buffer writes and reads, scaling,
named-delay audio and signal-controlled playback. Upstream help is unchanged.

## Arpeggiator dependency closure

The original arpeggiator/arp abstractions now load with makenote2, delete,
pipe2 and the modern tempo implementation. The complete native audit reaches
277/643 ELSE and 82/193 Cyclone (359/836, 42.9%), with zero load failures
and no regressions from the previous clean set. All 88 extension integration
tests pass, including note-off, stop, external/internal clock and random mode.

The args-example companion and avg follow-up passes its creation-argument,
mean/count/reset regressions and the unchanged args/avg help checks. All 91
extension integration tests pass. Latest incremental audit: 279/643 ELSE and
82/193 Cyclone (361/836, 43.2%), with zero load/check failures.

The harmonic-list and chrono dependency pass reaches 283/643 ELSE and
82/193 Cyclone clean help loads (365/836, 43.7%) in the incremental audit.
The unchanged chrono, bangdiv, list.harm and list.inc help patches
pass. All 93 extension integration tests pass.

## Usage-ranked gates, panning and filters

The complete 836-patch audit reaches **307/643 ELSE** and **82/193 Cyclone**
clean loads: **389/836 (46.5%)**, up 24 from the preceding pass. No previously
clean patches regressed, and there are zero load/check failures. All 96 extension
integration tests pass. The audit ranking now attributes clone failures to
the missing namespaced abstraction rather than the available clone class.
All original upstream help and companions remain byte-for-byte unchanged.

The bandstop and gate-helper help patches are clean. The pan/pimp/cusp help
examples still expose multichannel output-path incompatibilities, and moog
help retains additional missing dependencies/data diagnostics. These are
reported as Needs work; registration and passing DSP tests do not imply
that the containing help patch is fully supported.

## Usage-ranked bank and random-source dependency closure

The next full native audit and 11 affected-help rechecks reach **331/643 ELSE**
and **83/193 Cyclone**, or **414/836 (49.5%)** clean loads. That is 25 additional
clean help patches, with no regressions and zero load/check failures. All 100
extension integration tests pass. Bank, bp2bank, resonbank2, blip, vosim, xmod,
comb-filter, note.out and Cyclone rand help are clean. Compressor help still
needs its companion dynamics dependencies; OSC routing sources carrying GNU
licensing remain excluded. The new random helper is independently MIT-authored.
All 923 upstream help/companion assets retain their pinned bytes.

## Usage-ranked control, conversion and buffer/DSP pass

The full native audit reaches **340/643 ELSE** and **103/193 Cyclone**,
or **443/836 (53.0%)** clean help patches, up 29. There are no regressions
from the previous clean set and no load/check failures. All 103 extension
integration tests pass. Numeric regression coverage includes counter wraparound,
mean reset/count, sample-accurate delay, named-buffer writes, angle conversion
and external aftertouch bytes. Upstream limit~ and listfunnel implementations
with restricted source notices remain excluded. All original upstream help
and companion assets retain their pinned bytes. These remain native
load/render checks, not a claim of complete interactive/platform parity.

The bare counter alias follow-up makes its unchanged help clean. Final totals
for this pass: **340/643 ELSE**, **104/193 Cyclone**, **444/836 (53.1%)**,
up 30 from the preceding pass. All 104 extension integration tests pass.

## Usage-ranked scores and live-processing pass

The full 836-patch native audit plus the final score/reverb dependency rechecks
reach **363/643 ELSE** and **104/193 Cyclone**, or **467/836 (55.9%)**, up 23
clean patches. There are no regressions from the preceding clean set and no
load/check failures. All 108 extension integration tests pass, including timed
pattern cancellation, score2 companion-file playback/stop, tempo conversions
and saved-array wavetable output. Score, score2, speed, pattern, live granular/
spectral and stereo-reverb help are clean; mono-reverb and wavetable help retain
additional diagnostics and are not presented as fully supported. All original
upstream help and companion bytes remain pinned and unchanged.
