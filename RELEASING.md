# gpui-pd 0.1.5 release

Publish gpui-pd 0.1.5; pd-runtime and pd-engine-sys remain at 0.1.4.
The engine/runtime crates have no source changes in this release.

## Scope

Android and Windows recording commands export video, device audio and narration.
Native/Android assist replay disables the model. Optional no-wait trimming uses
pointer, speech and audio activity; raw recordings and prompt metadata remain.
Voice defaults on and narration adds editable blue Pd comments without a prefix.
MCP and JavaScript control menu, toolbar, status bar, dock and mobile fullscreen.
Stop cancels speech and virtual pointer movement together. User pointers replay
in purple. Live assistant requests still need a signed-in desktop Codex bridge.

Windows capture is optional through native-recording. Native video capture on
macOS/Linux is not implemented. FFmpeg and scrcpy are external tools, not bundled.
Assist files do not bundle companion assets. Help downloads separately at runtime.

## Validation

A recorded native tour passed replay on Android hardware and Chrome/WASM:
device narration, blue comments, virtual pointer/highlight alignment, pause
retention, Stop cancellation, trusted pointer capture and no model requests.
The public Android replay command also passed through the USB MCP relay with
the model disabled. No macOS/Linux/iOS hardware testing is claimed.

Before upload run source/license audit, package preflight, native/browser tests
and cargo publish --dry-run. Exclude private assist fixtures, recordings, logs,
credentials, help/tutorial corpora, DICOM files and consumer application trees.

## Publication

Commit reviewed source, then publish only gpui-pd:

```sh
cargo publish -p gpui-pd --dry-run
cargo publish -p gpui-pd
```

Tag the source commit v0.1.5 and create release notes. Update consumers to pin
0.1.5 and rebuild their shared runtime from the tagged source before pushing.
Monitor the existing Pages workflow. Consumer signing belongs to its workflow.
