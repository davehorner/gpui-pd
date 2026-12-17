# Build commands

The root justfile follows the Python-driven conventions in gpui-pd-chord-bank. Python 3.11+ and just are the entry points; npm is not needed. Use `just --set python python3 doctor` if your interpreter is named python3. Recipes run from the repository root.

| Command | Result |
| --- | --- |
| `just doctor` | Tool locations and platform/features |
| `just setup` | Pinned Emscripten 7.0.4, wasm-bindgen 0.2.130, Rust WASM target |
| `just run` | Existing scripts/help-browser JavaScript app through the local Pd shell |
| `just dev` | Same app with JavaScript hot reload |
| `just run "../Live-Electronics-Tutorial/app"` | Another shell app through this checkout's current host |
| `just editor` | Standalone native Rust editor |
| `just check` | Cargo checks for all enabled native targets |
| `just host` | Optimized custom gpui-pd-shell executable |
| `just native` | Optimized native editor and shell executables |
| `just web` / `just wasm` | Optimized UI + shared engine + static dist/ |
| `just web-ui` | Optimized UI/site, reusing the existing engine |
| `just web-debug` | Debug UI/site, reusing the existing engine |
| `just engine` | Shared WASM engine with reviewed ELSE/Cyclone extensions |
| `just serve` / `just serve 8080` | Static hosting on a random or chosen localhost port |
| `just test` | Native Pd and editor tests with runtime help disabled |
| `just test-web` | Host contracts and actual WASM engine smoke test |
| `just audit` / `just verify-web` | Licensing / built-site validation |
| `just pages` | Build and validate the existing Pages workflow's artifact |
| `just release-check` | Crate metadata and package-file inspection |
| `just sizes` | Built WASM/gzip sizes and provenance |
| `just all` | Native executables and optimized web site |

Native builds require the platform GPUI/audio development libraries. `windows`, `macos` and `linux` recipes must be run on their corresponding OS; these build executables, not signed installers. GStreamer is excluded from the default feature set. Customize native features using, for example, `just --set features shell-bindings,ext-else,ext-cyclone host`. Use `just help-none native` or `just help-none web-ui` to disable runtime help. The regular Pages build retains runtime help support.

With the default `mcp` feature, `run` and `dev` start a localhost endpoint on a random port and record its URL/PID in target/mcp-runtime.json. `just mcp-info` reads it. Existing GPUI_PD_MCP_PORT / GPUI_PD_MCP_INFO_FILE environment settings take precedence; remote bridges additionally need your session token. The entry points use Cargo's normal dependency tracking, including new untracked source modules.

## Dependency compatibility

The workspace uses GPUI Kit/Shell 1.0.0 and QuickJS 0.15.1. A local `vendor/gpui-shell` override updates the shell's QuickJS requirements so native builds link one C engine. `vendor/accesskit_windows_034` ports the existing stale-window accessibility fix to the AccessKit 0.34 API used by GPUI 1.0. Keep these overrides until upstream releases include the corresponding changes; details are in each directory's `PATCH.md`.

The WASM Rust bindings and workspace-local CLI both use wasm-bindgen 0.2.130. Run `just setup` after upgrading an older checkout. For optional GStreamer builds and tests on Windows, prepend the SDK's `bin` directory to `PATH` as shown in [the media backend setup](media-gstreamer.md), so unrelated DLLs elsewhere on `PATH` do not shadow the SDK runtime.

## Android recordings

Install scrcpy and ADB on the recording computer, enable USB debugging and
authorize the phone. These recipes work on Windows, macOS and Linux:

```text
just record-android phone.mp4
just record-assist-android tour.mp4 "Show me around the current patch"
just record-assist-android-no-wait short-tour.mp4 "Show me around the current patch"
```

Filename comes first, then the assistant prompt. Relative filenames go under
`target/recordings/` (ignored by Git); absolute paths are supported. Existing
recordings are never overwritten. Screen video uses H.264 and device audio uses
AAC in MP4. Audio includes captured Pd output and device narration, not the
computer microphone. scrcpy forwards the phone audio to the computer while
recording. Android 11+ and working device audio capture are required by default.

The assist recipe opens the installed debug chord-bank app, builds/starts a
temporary local relay, and connects the phone bridge automatically. Rust/Cargo,
Node, and a signed-in Codex executable on PATH are required (no npm). Install
the current assistant/fullscreen-enabled chord-bank APK once beforehand. Override
the installed package with `--package` or a prebuilt relay with
`GPUI_PD_MCP_RELAY`. Providing `--url` uses an already connected relay instead.
The phone's existing patch is used; the prompt may change it.
It refuses to interrupt an existing assist or pending request. Video starts
before the prompt is submitted and stops after the reply/narration finishes.
Alongside the MP4 it writes `.assist.json` for offline replay, `.recording.json`
with the prompt/result details, and a `.scrcpy.log`. The full prompt is also
embedded in `.assist.json` (and `.raw.assist.json` for no-wait recordings). Video retains real waiting
time; the assist timeline uses the editor's usual model-wait removal.

The `record-assist-android-no-wait` variant also requires FFmpeg/ffprobe. It
records the full wall clock, then trims intervals without human/virtual pointer
movement, meaningful editor changes, narration, or audible device output. Small
gaps are merged and transitions padded; continuous Pd sound is deliberately kept.
It saves the original `.raw.mp4` and `.raw.assist.json`, a shortened MP4 and
retimed `.assist.json`, plus `.activity.json` and `.edit.json` with source/output
ranges. Timing alignment uses a host-monotonic estimate; speech and audio activity
protect spoken segments. The edit report records the threshold and timing basis.

While an assist is recording, trusted mouse/touch input inside the application
window is captured with window-relative coordinates, dimensions, pressed state,
and wall/timeline timestamps. Leaving the window hides it. The human pointer is
purple in the recording and offline assist replay; virtual-pointer styling is
unchanged. Synthetic browser input is excluded. Native capture observes window
mouse events. Pointer recording is limited to an active assist, not global input.

By default it enables Android immersive fullscreen and read aloud before
recording, hiding system bars and navigation buttons. It also hides the editor
menu bar, editor toolbar (both rows), dock and application status bar, including pointer/speech status.
The dock stays hidden even if new console output arrives; its previous open state
and selected panel are restored afterward.
It restores their previous visibility and the previous
fullscreen/speech settings after recording, stops only its own relay/bridge,
and removes its own USB forwards. The app stays open. Startup logs are under
`target/recording-services/`. Use `--keep-system-bars` or `--no-narration` to opt
out of those temporary settings.

JavaScript can use `await pd.fullscreen(true)`, `await pd.fullscreen(false)` or
`await pd.fullscreen()` to query. MCP uses action `fullscreen` with argument
`true`, `false`, or an empty query. Android uses the native `PdDeviceWindow`
bridge; browser fullscreen follows the browser's user-gesture restrictions.

Close a plain recording with Ctrl+C. Ctrl+C during an assist also cancels the
assistant and saves the partial timeline/video. Both recipes accept an optional
device serial as the next argument, or use `ANDROID_SERIAL`. The assist recipe
then accepts an endpoint URL and workspace override. Its default workspace is
`remote/android-SERIAL`, matching the USB connector.

```text
just record-android short.mp4 "" 5
python scripts/record-android.py tour.mp4 "Show me around" --assist --url http://127.0.0.1:8765/mcp --workspace remote/android-SERIAL
```

The Python entry point also offers `--preview`, `--no-audio`, and an assist
`--timeout` (600 seconds by default). Video-only recording works on older phones.

## Replay an assist on Android

```text
just play-assist-android clean-tour-complete.assist.json
just play-assist-android "target/recordings/clean-tour-complete.assist.json" SERIAL
```

Pass the assist JSON filename, not the MP4. Paths resolve from the current
working directory, then `target/recordings/`; absolute paths work too. The
recipe opens the installed debug chord-bank app and starts its temporary USB
bridge automatically. Its owned relay disables the model backend before any
model process can start. Codex, a ChatGPT login, scrcpy and FFmpeg are not needed
for playback; ADB, Node and the relay (or Rust/Cargo to build it) are needed.
Narration uses the device voices and the saved speech setting. Saved highlights,
virtual-pointer movements and subpatch navigation replay from the timeline.
The command waits for playback and narration to finish, then cleans up its own
bridge/relay and restores the previous menu, toolbar, status bar, dock and
fullscreen settings. Ctrl+C stops playback and restores those settings too.
The current patch is replaced by the assist's saved patch; an active assist or
pending assistant request is left alone. It never sends an assistant prompt.

The Python entry point also supports `--package`, `--serial` and `--timeout`:
`python scripts/play-assist-android.py file.assist.json --serial SERIAL`.

## Replay the same assist on desktop

```text
just play-assist-native clean-tour-complete.assist.json
```

Uses the same assist filename/path rules and replay engine as Android, with the
model backend disabled. No Codex account, phone, ADB, Node, scrcpy or FFmpeg is
needed. Rust/Cargo and native GPUI/audio dependencies are required to build the
player. It opens a new desktop window, waits for the assist and device-voice
narration to finish, restores its UI, and leaves the editor open. Ctrl+C stops
replay without closing that window. The model remains disabled in that window.

If the sibling `../gpui-pd-chord-bank/app` shell app exists, it is used by default
to supply the same companion patches as Android. Otherwise it uses standalone
gpui-pd. The assist includes its patch and timeline; external abstractions and
sample files still come from the selected application. Override the host with:

```text
python scripts/play-assist-native.py file.assist.json --standalone
python scripts/play-assist-native.py file.assist.json --app /path/to/app
```

`--app` expects a prepared shell directory containing `gpui-shell.json`.
`--timeout SECONDS` overrides the playback deadline. Per-run localhost endpoint
and editor logs are saved under `target/native-playback/`; each run uses a free
port and leaves existing desktop instances alone. Device voices can differ from
the Android voice used when recording.

## Record native video and assistant tours

```text
just record-native desktop.mp4
just record-native short-desktop.mp4 5
just record-assist-native tour.mp4 "Show me around the current patch"
just record-native-no-wait trimmed.mp4
just record-assist-native-no-wait short-tour.mp4 "Show me around the current patch"
```

Native **video recording currently supports Windows 10 1903+**. It uses Windows
Graphics Capture for the selected editor window (not the desktop), CPAL WASAPI
loopback for the default speaker output, and an external FFmpeg for MP4
finalization. It records Pd sound and device-voice narration; other applications
playing through that speaker output are also audible. It does not capture the
microphone. No virtual audio device, GStreamer or additional Python packages
are needed. The capture feature is optional and does not change normal builds.
Keep the window size fixed while recording; minimizing/closing it can stop capture.

The native `-no-wait` recipes use the same activity-based editing as Android.
They preserve user/virtual-pointer movement, keyboard/scroll activity, meaningful
edits, speech and audible output, and cut idle/model-thinking gaps with padding.
The first captured frame and assist start are aligned using the same computer's
clock. Outputs include the shortened MP4 and retimed `.assist.json`, original
`.raw.mp4` and `.raw.assist.json`, `.activity.json`, and `.edit.json` source/output
ranges. FFprobe is required in addition to FFmpeg. Speech is preserved even when
its recorded volume is below the audio threshold. Audio-only spikes shorter than
10 ms do not keep an otherwise idle segment; recorded interaction metadata still
protects deliberate clicks and other control activity. Continuous music stays intact.
These modes capture new activity; `--replay` plays an already-edited timeline
and is used without `--no-wait`.

The first argument is the MP4 filename. Relative names go under
`target/recordings/`; existing files are never overwritten. Plain `record-native`
records until Ctrl+C or the optional duration in seconds. The editor stays open.
The native shell/standalone host selection matches `play-assist-native`.
Both recipes hide the menu, editor toolbar, status bar and dock, then restore
their previous states afterward.

`record-assist-native` takes a filename and then a prompt. It enables the model
backend and requires Codex on PATH with an existing login, just like Android
tour recording. It captures an actual assistant turn with device narration,
virtual-pointer movements, highlights and subpatch visits. Voice is on by default,
and each spoken passage becomes an editable Pd comment in the current canvas.
Narration comments contain only the spoken text and use the virtual pointer's
blue (`#2563eb`); their type is tracked by object ID, not a visible text prefix.
Alongside the MP4 it
saves `.assist.json` for model-free replay, including the complete prompt,
`.recording.json` with capture timing/audio details, and a `.capture.log`.
Raw video/audio tracks are removed only after successful MP4 finalization;
failed captures preserve them for diagnosis.

The Python entry point supports `--fps` (default 30), `--no-audio`, `--app`,
`--standalone`, and `--timeout`. To record an existing assist without a model:

```text
python scripts/record-native.py replay.mp4 --replay tour.assist.json
```

## Application packaging

The crate owns the editor, runtime and shell. A consumer owns pd-app.json, patches, icons, application IDs, platform wrappers and signing. Supply a chord-bank/tutorial-style checkout when packaging mobile applications:

```text
just android "../gpui-pd-chord-bank"
just android-install "../gpui-pd-chord-bank"
just android-release "../gpui-pd-chord-bank"
just ios-simulator "../gpui-pd-chord-bank"
just ios-device "../gpui-pd-chord-bank"
```

These refresh the consumer's shared web runtime from this source checkout, then invoke its Python builder with PD_ROOT and --local-pd. Android needs Java/Android SDK; native iOS needs macOS, Xcode and the consumer's signing configuration. `just iphone-web` builds the ordinary static WASM site for Safari. Release signing and archive names remain governed by the consumer's existing build/release wizard.

The PowerShell build-web.ps1 and setup.ps1 commands remain compatible wrappers around the same Python implementation. Other operating systems do not need PowerShell. The existing GitHub Pages workflow continues to use that common implementation.
