# pd-engine-sys

Pinned official Pure Data C sources and raw Rust embedding bindings. Most hosts
should use `pd-runtime`, which manages instance ownership and serializes calls.
This crate provides no editor, audio device, transport, or song catalog.

Source: [davehorner/gpui-pd](https://github.com/davehorner/gpui-pd).
The current release is `0.1.2`. Rust 1.100 is the tested
minimum toolchain; a platform C compiler is required with `native`.

```toml
[dependencies]
pd-engine-sys = { version = "0.1.2", features = ["native"] }
```

Use a local path dependency when developing the engine itself.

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

The package declares BSD-3-Clause and retains upstream notices; see `LICENSE`.
The OOURA FFT source has its own notice, preserved in the source and
`LICENSE-FFT.txt`. Retain these notices when redistributing the engine.
Review compatibility code and dependency notices when distributing a host.
Publication is restricted to crates.io. The repository's
`RELEASING.md` records the package checks and dependency publication order.
