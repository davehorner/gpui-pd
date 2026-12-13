# Embedded `pd~`

The engine registers `pd~` on native and WASM. It runs a child patch in an
isolated libpd instance, using the same compiled engine and extension classes.
No external Pd installation or second engine binary is required. This MIT
adapter is host code; upstream sources and help patches remain unchanged.

Supported interface:

- `[pd~ -ninsig 2 -noutsig 2]`: defaults to stereo, with 0–32 channels per side.
- `pd~ start [-nogui] child.pd` and `pd~ stop`; restarting releases the old child.
- Child `[adc~]` / `[dac~]` exchange audio with the object's signal ports.
- The first outlet carries child `[stdout]` messages. Other messages sent to
  the object use the selector as the child receiver and the arguments as its
  message, for example `frequency 440` or `test hello 42`.
- Patch paths resolve from the parent canvas, including its search paths.
  Children inherit the host's embedded abstraction search paths. Their symbols,
  receivers, DSP, and patch state are independent of the parent's.
- With `ext-else`, the original `abs.pd~` and `sendmidi` abstractions are embedded.
  Native tests exercise the unchanged `abs.pd~` wrapper's Start and stereo audio.

Processing is synchronous at the parent's sample rate and requires 64-frame
blocks. It does **not** launch an OS process or browser Worker, provide crash
isolation, or parallelize DSP. `-fifo` is accepted for patch compatibility but
does not insert asynchronous FIFO latency. Executable/scheduler path overrides,
arbitrary Pd command-line flags, and a separate child GUI are unsupported.
Nested starts are limited to 16; stdout queues are bounded to 64 messages per
processing call. Child patches must have the objects available in their host's
engine; adding `pd~` does not enable every ELSE/Cyclone object.

Validation:

```powershell
cargo test -p pd-runtime --features native,ext-else,ext-cyclone --test pd_child
python scripts/build-engine.py
.tools/emsdk/node/24.19.0_64bit/node.exe scripts/test-child-engine.mjs
```

Tests cover stereo audio, receiver isolation, messages/stdout, missing files,
stop/restart, and the ELSE wrapper on native; the optimized WASM test covers
stereo audio, messages/stdout, and repeated stop/restart. Android device testing
is still required. Browser `abs.pd~` also requires an ELSE-enabled engine;
the standalone Emscripten build currently includes vanilla Pd and `pd~`.
