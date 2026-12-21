# gpui-pd 0.1.9 release

Publish pd-runtime 0.1.6 before gpui-pd 0.1.9. The runtime and editor now pass typed Pd atoms through native and browser sessions. pd-engine-sys remains at 0.1.5.

## gpui-pd 0.1.8 release

Publish in order, waiting for each version to resolve on crates.io before proceeding.

1. `pd-engine-sys 0.1.5` keeps patches with missing ports editable.
2. `pd-runtime 0.1.5` adds nonblocking receiver discovery for session feeds.
3. `gpui-pd 0.1.8` adds session clock messages, synchronized playback and timed controls.

Run `python scripts/release-preflight.py --publishing`, `python scripts/audit-licenses.py`,
`node tests/session-playback.mjs` and `cargo publish --workspace --dry-run`.
Verify that the package includes the session monitor and excludes local recordings
and scratch patches. Update consumers pinned to 0.1.7 after publication.

## Previous release (0.1.7)

Publish gpui-pd 0.1.7. pd-runtime and pd-engine-sys remain at 0.1.4.

## Scope

Adds configured offline assist assets and playback controls independent of MCP;
transient blue thinking/narration comments; and bounded Android timeline export.
Supports negative Pd canvas coordinates consistently in drawing, scrolling,
pointer placement and hit testing. Keeps original patch coordinates intact.

Adds fullscreen controls and window-mode menus on native/WASM, a Dock/Minimize
menu, complete Close menus and reliable browser fullscreen gestures. JavaScript
output uses a three-line fading overlay, suppressible for the document session;
JavaScript output no longer opens the dock automatically. Includes the unmodified
Inter Bold font with its SIL OFL license for visible state labels.

The accepted gpui-pre 0.3.16 accessibility prepaint retry issue remains until a
published snapshot includes https://github.com/zed-industries/gpui/pull/423.
No local GPUI dependency patch is shipped.

## Validation and distribution

Run library tests, native shell/WASM checks, JS and recording-script tests,
license audit, exact package inventory and cargo publish --dry-run.
Negative-coordinate interaction was checked on Windows, Android and WASM.
Configured offline playback controls were checked with MCP disabled on all three.
No macOS/Linux/iOS interactive testing is claimed.

Exclude private recordings, credentials, DICOM, tutorial and downloaded help
corpora from gpui-pd. The explicitly selected chord-bank tour belongs only in
chord-bank/patch and is intentionally embedded in that app. Tag gpui-pd v0.1.7
and refresh consumers from this exact source revision before pushing them.

## Windows accessibility dependency override

The desktop workspace currently patches accesskit_windows 0.35.3 from vendor/accesskit_windows to return UIA_E_ELEMENTNOTAVAILABLE for geometry requests racing native window destruction. This is separate from the earlier GPUI duplicate-node issue. Preserve the vendored MIT/Apache licenses. See vendor/accesskit_windows/README.gpui-pd.md for the reproducer. Cargo workspace patches do not propagate through published library dependencies; downstream application workspaces need the same override until an upstream release includes this fix. Do not claim published gpui-pd alone carries this dependency fix.
