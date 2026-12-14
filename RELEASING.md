# gpui-pd 0.1.6 release

Publish gpui-pd 0.1.6. pd-runtime and pd-engine-sys remain at 0.1.4.

## Scope

Adds borderless fullwindow mode with optional minimize, maximize and close
controls, including icon dragging and three-second hold menus. MCP and JavaScript
control the document header, fullwindow mode and window controls. Window and Help
menus show visibility state, toggle their panels, and sort entries alphabetically.
Explicitly opening an empty Pd console now works. Native startup opens one included
audio example without starting timed Catalog playback.

Uses published gpui-pre 0.3.16 without a local dependency patch. Its known
accessibility prepaint retry bug can panic in debug timed Catalog playback and
leave stale accessibility data in release builds. The fix is merged upstream in
https://github.com/zed-industries/gpui/pull/423 but is not yet in gpui-pre.

## Validation

Run library tests, native shell and WASM checks, source/license audit and
cargo publish --dry-run before upload. Windows icon dragging was tested on all
three controls. Three-second drag-then-hold behavior has unit coverage; the native
automation cannot physically hold that gesture. No macOS/Linux/iOS testing claimed.

Exclude private assist recordings, credentials, DICOM and tutorial/help corpora.
Publish only gpui-pd, tag the source v0.1.6 and update consumers to pin 0.1.6.
Consumer web runtimes must be refreshed from this source for WASM UI changes.
