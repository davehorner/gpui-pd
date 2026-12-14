# pd-engine-sys

Pinned official Pure Data C sources and raw Rust embedding bindings. Most hosts
should use `pd-runtime`, which manages instance ownership and serializes calls.
This crate provides no editor, audio device, transport, or song catalog.

Source: [davehorner/gpui-pd](https://github.com/davehorner/gpui-pd).
This source release is `0.1.4`. Rust 1.100 is the tested
minimum toolchain; a platform C compiler is required with `native`.

```toml
[dependencies]
pd-engine-sys = { version = "0.1.4", features = ["native"] }
```

Use a local path dependency when developing the engine itself.

Version 0.1.4 adds reviewed slider2d and wt2d support and editor/media bridge
fixes. `ext-else`, `ext-cyclone` and native `media-gstreamer` remain opt-in.

## Optional permissive ELSE selection

Enable both `native` and `ext-else` to compile the reviewed ELSE selection:

```sh
cargo check -p pd-engine-sys --features native,ext-else
```

This crate owns the reviewed pinned permissive files listed in `vendor/else/manifest.json`; the
source hash/license verifier defines the exact selection.
The selection combines ELSE v1.0-rc1 with reviewed files from revision
`5ccb4d0b0771473c14f8d0f0ec39b1487c13eb4c`, and the native editor bridge.
`vendor/else/manifest.json` records the explicit source allowlist, hashes,
and license basis. Original vendored files remain unchanged; build adapters
are generated separately.

GPL-derived `fdn.rev~`, `pluck~`, `click`, and `separate` implementations are
excluded. Independent MIT compatibility code lives in `src/else`; BSD Pd
`rev3~` supplies the reverb substitute. The substitutes have documented limits
and are not acoustically identical. Default builds remain vanilla Pd.

Tutorial lesson data is not part of this crate. The separate JavaScript tutorial
app reads its existing repository tree with companion files and notices. The extended ELSE engine
currently targets the native shell; the separate browser engine is unchanged.
See the workspace's `docs/ext-else.md` for scope and validation.

## Source and features

The source revision is `35d40769d4d6130c017c6fddc93ed74c8dabf0f6`, also recorded
in `src/pure-data-revision.txt`. The vendored tree contains upstream's embedding
API; it does not depend on Plugdata or the third-party `libpd-wasm` package.

Default features are empty. Enable `native` to compile the vendored C library on
native targets. `build.rs` reads upstream's `libpd/Makefile` source lists and
adds the live-editor bridge, native helpers, `bob~`, `lrshift~`, and the host-provided `[js name]` extension. A bang into `[js name]` requests foreground execution of the matching embedded `[text define -k name]` buffer by gpui-pd. This extension is not part of upstream Pd and does not execute JavaScript inside the audio callback. No installed
system Pd library is required. A working platform C compiler is needed.

For `wasm32-unknown-unknown`, this crate exposes constants but does not link the C
engine into the Rust module. The browser engine is built separately with
Emscripten by the gpui-pd workspace's `scripts/build-engine.py`; `pd-runtime`
packages its loader, WASM, and AudioWorklet support. No npm packages are used.

## Native integration

The block size is 64 frames (`BLOCK_SIZE`). Raw bindings are unsafe: callers
must initialize Pd, select the correct instance before operations, serialize
access, manage patches and bindings, and free their instances. Prefer
`pd_runtime::native::Engine` unless implementing a low-level host.

Windows uses the included pthread compatibility layer and required Windows
audio/network libraries. Linux uses pthreads, libm, and libdl. The working tree
also selects `machine/endian.h` for macOS/iOS; this build fix is included in `0.1.2`. Android builds
need the NDK and app-private writable patch storage in the host. The glob
adapter resolves Bionic glob on API 28+ and reports an error on API 26â€“27.

## Validation

From the gpui-pd source workspace:

```sh
cargo check -p pd-engine-sys --features native
cargo test -p pd-runtime --features native -- --test-threads=1
python scripts/verify-pd-packages.py
```

Runtime tests exercise real PCM, instance isolation, arrays, widget feedback,
and live structural edits. The package check stages Cargo-listed files in an
isolated workspace to catch missing distribution files.

## Licensing and release status

The local package declares `BSD-3-Clause AND MIT AND WTFPL`: upstream Pd is BSD,
the independently authored compatibility layer is MIT, and the reviewed ELSE
selection is WTFPL. Retain `LICENSE`, `LICENSE-ELSE-WTFPL.txt`, the MIT notice in
`src/else/LICENSE-MIT.txt`, and source-level notices when distributing this build.
The OOURA FFT source has its own notice, preserved in the source and
`LICENSE-FFT.txt`. Retain these notices when redistributing the engine.
Review compatibility code and dependency notices when distributing a host.
Publication is restricted to crates.io. The repository's
`RELEASING.md` records the package checks and dependency publication order.

## Optional external libraries

`ext-else` enables the curated ELSE selection.
`ext-cyclone` enables the 50-class Cyclone selection and upstream DSP-toggle abstraction. Both are opt-in
and may be combined; neither changes default vanilla builds. Use explicit
`cyclone/` names to avoid collisions. The current external-library integration
is native; the separate WASM engine is not yet extended.

See [Cyclone support](../../docs/ext-cyclone.md) for classes, source pins, licensing and tests.
