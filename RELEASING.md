# Pd 0.1.3 release

Publish pd-engine-sys, pd-runtime, then gpui-pd at 0.1.3 from one reviewed
source commit. The preceding release is 0.1.2. Rust 1.100 is the validated toolchain.

## Scope

This release adds the reusable gpui-pd-shell host and shell-bindings, opt-in
native ELSE/Cyclone support with reviewed permissive source manifests, native-only
GStreamer audio decoding, and MCP native/Android/browser bridges. It also includes
live abstraction/GOP/array editing, widget/rendering fixes, help search/auditions,
lean core-only bundles, and catalog-first runtime help from the separate pd-help
release. Help is not staged in downstream Pages builds or embedded in these crates.

Application patches and songs belong to consumers. The shell chord-bank app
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
Do not upload dirty or unverified packages. Tag the final source commit v0.1.3,
create GitHub release notes, and monitor the existing optimized Pages workflow.
The shell app can then pin the exact source SHA and test its native release jobs.
Platform release signing also requires each consumer's configured credentials.
