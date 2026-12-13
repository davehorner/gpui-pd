# Released help ZIP verification

Tested 2026-12-13 against the pinned `davehorner/pd-help` v0.1.1 release:
146 Vanilla, 643 ELSE and 193 Cyclone help patches, with 1,238 companion/source
files. No upstream help was edited. Help files remain external to application packages.

| Configuration | Patches audited | Clean load/render/console | Failed | Traps/timeouts |
| --- | ---: | ---: | ---: | ---: |
| Windows native, ext-else + ext-cyclone, no GStreamer | 982 | 625 | 357 | 0 |
| Windows Chrome, optimized Vanilla WASM engine | 982 | 140 | 842 | 0 |
| Android 15 WebView on Moto g 5G, same WASM engine | 982 | 140 | 842 | 0 |

Native clean counts by library: Vanilla 145/146, ELSE 376/643 and Cyclone
104/193. WASM clean counts: Vanilla 140/146, ELSE 0/643 and Cyclone 0/193.
The WASM build does not contain the native extension classes; these are actual
failures, not successful extension coverage. Vanilla failures include missing
extra objects such as `sigmund~` and unavailable browser socket operations.
The native `help-intro` patch also references unsupported extra classes.

The audit enables DSP, sets the audition output level to 0.55, renders one
second per patch without clicking controls, and captures console diagnostics.
Native produced 202 on-load signal observations; WASM produced 21. Silence in
this test does not establish that a patch cannot make sound after interaction.
PCM measurements do not establish acoustic output on speakers. This is not a
complete editor GUI, native Android, signing or restart-persistence test.

Both real browsers fetched the live catalog before any pack, downloaded all
three released ZIPs, verified pinned hashes and every companion, mounted all
1,238 files, and reopened all libraries using an offline memory cache. The
production IndexedDB cache is separate from this memory-cache test.

These tests found and fixed:

- The `github.io` Pages redirect lacks a CORS header needed by Android WebView.
  Browser pins now use the direct `dave.thehorners.com/pd-help/` mirror.
- Saved `#N struct` declarations used a pointer-returning C function as a void
  message method. A generated WASM adapter discards that return value safely.
- `element` registered a destructor with an unused second argument. The
  generated WASM build gives it the one-argument destructor signature.
- Failed streaming-thread creation was ignored; opening/closing `readsf~` and
  `writesf~` could wait for a nonexistent thread. WASM now rejects unsupported
  streaming requests and cleans up without waiting. This does not implement
  threaded streaming-file playback.

The pinned upstream C sources are unchanged; adaptations apply to build copies.
The optimized WASM engine is 1,263,367 bytes, 336 bytes larger than the preceding
engine in this preflight. Original failure evidence remains in debug audit files.

Reproduce using [help-distribution.md](help-distribution.md). Raw per-patch
console/PCM reports are in `target/released-help-tests/native/summary.json`,
`webview-19222.json` and `webview-9229.json`; these generated reports are not
embedded in applications or silently written into the immutable help release.

## Built WASM app with an empty browser profile

`scripts/test-wasm-help-cold-start.mjs` additionally tested the complete built
editor in visible Chrome with zero initial origin storage and HTTP caching
disabled. The catalog and all three ZIPs returned HTTP 200 without disk cache
or a service worker. All four pinned blobs appeared in production IndexedDB.
Vanilla, ELSE and Cyclone help files opened in the actual editor, and the
oscillator produced non-silent AudioWorklet meter data (about -17.7 dB RMS).

Reloading the app reused persisted help without new help downloads. After
disabling network access, all three libraries reopened successfully. This
caught and fixed an extra core-assets fetch on each newly mounted help library;
the host now merges verified help files into its resident library instead.
An automated host regression rejects any such offline fetch and checks that
consumer companion files remain mounted. Extension patch loading here does not
establish support for their missing WASM DSP classes.

Evidence: `target/released-help-tests/wasm-cold-start.json` and the corresponding
PNG. The local test server is separate from the hosted Pages deployment.
