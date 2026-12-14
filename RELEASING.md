# Pd 0.1.4 release

Publish pd-engine-sys, pd-runtime, then gpui-pd at 0.1.4 from one reviewed
source commit. The preceding release is 0.1.3. Rust 1.100 is the validated toolchain.

## Scope

This release adds the reusable Assistant and separate MCP docks, contextual tours,
virtual pointer/highlight/source-line controls, device narration, live Source
editing, and offline assist record/replay. Model-wait intervals are omitted by
default. Assistant runs receive new Pd console diagnostics; errors overlay the
patch without resizing it. Sidebar/dock/status controls are shared by MCP and
JavaScript. Desktop and Android replay/UI flows and the WASM host were tested.

Offline playback does not require MCP or a model connection. Live assistant
requests require MCP and an available signed-in Codex desktop bridge. Timeline
recording does not yet package companion assets, capture PCM, or export MP4.
Do not describe this as a complete portable audiovisual recording format.

Engine/runtime changes include slider2d and wt2d support, companion resolution,
array/live-edit fixes and shared WASM engine updates. A root justfile with a
portable Python driver covers development, builds and release validation.
GStreamer remains optional. Help remains runtime-downloaded from pd-help;
upstream help and tutorial files are not included in application/crate packages.

Application patches and songs belong to consumers. The gpui-pd-chord-bank app
ships its original Pd patch/companions and a prebuilt WASM runtime; it can pin
this published source commit for native builds. Do not bundle its patch or any
e_midi songs, tutorial lesson corpus, DICOM files, credentials or consumer trees
in gpui-pd. Upstream help patches/companions remain unchanged and retain notices.

The native/WASM build also adapts Pd's global loaded-module cache to retain
owned names instead of instance-owned symbols. This prevents stale-pointer
false cache hits and recursive abstraction loading after instance destruction.
The original pinned upstream source remains unchanged; a deterministic native
regression checks cache behavior across live and freed instances.

## Validation

Verify source allowlists/hashes with scripts/generate-else.py,
scripts/check-cyclone.py and scripts/check-extension-help.py. Run
scripts/release-preflight.py --publishing --registry, inspect Cargo file lists,
and run isolated package-content and registry publish dry-run checks. Validate
vanilla/default, lean shell, native extensions and browser fixtures. Do not
claim macOS/Linux/iOS/Android hardware signing or complete help playback based
only on loading/finite-audio checks. GStreamer remains opt-in and native-only.

## Upload order

Commit and push reviewed source, then for each crate in order:

```text
cargo publish -p pd-engine-sys --dry-run
cargo publish -p pd-engine-sys
cargo publish -p pd-runtime --dry-run
cargo publish -p pd-runtime
cargo publish -p gpui-pd --dry-run
cargo publish -p gpui-pd
```

Wait for each dependency to resolve on crates.io before verifying the next.
Do not upload dirty or unverified packages. Tag the final source commit v0.1.4,
create GitHub release notes, and monitor the existing optimized Pages workflow.
The shell app can then pin the exact source SHA and test its native release jobs.
Platform release signing also requires each consumer's configured credentials.
