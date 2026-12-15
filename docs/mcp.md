# MCP control of the running editor

Build the native shell with the optional `mcp` feature:

```powershell
cargo build --features mcp,shell-bindings --bin gpui-pd-shell
$env:GPUI_PD_MCP_PORT = '8765'
.\target\debug\gpui-pd-shell.exe dev -d <your-shell-app-directory>
```

Add `ext-else,ext-cyclone,media-gstreamer` to the features when needed by the library. MCP is disabled unless `GPUI_PD_MCP_PORT` is set. Use `0` to choose a free port; the shell prints the actual `http://127.0.0.1:PORT/mcp` endpoint to stderr. Removing the environment variable disables the endpoint on the next launch.

Configure an MCP client with that Streamable HTTP URL. It attaches to the existing shell process; it does not launch a separate invisible Pd engine. No npm is needed.

Shell JavaScript can instead call `startMcp(0)` from the `gpui-pd` module during
initialization, with the same optional host feature. It returns the localhost
URL and reuses an already-running endpoint on hot reload. The port environment
variable is not required for this entry point. Optional `GPUI_PD_MCP_INFO_FILE`
writes discovery JSON containing `url`, `pid` and `version`; launchers should
keep it out of source control and remove only their own process's file on exit.

## Tools

- `list_workspaces`: discover mounted shell workspace IDs and readiness.
- `pd_command`: provide `workspace`, `action`, and optional text `argument`.

Read actions: `examples`, `title`, `source`, `current`, `snapshot`, `selection`, `meters`, `levels`, `console`. `current`/`snapshot` return serialized patch data including nodes and connections. `source` returns Pd text. `levels` returns running, muted, RMS L/R, peak L/R and volume, in that order.

Control actions: `example` (catalog ID), `start`, `stop`, `message`, `volume` (0..1), `mute` (`true`/`false`), `clear-console`.

`sidebar`, `status`, and `dock` query or update the running workspace UI.
`fullscreen` queries with an empty argument or sets the window with `true` or
`false`. JavaScript exposes `await pd.fullscreen(true/false)` and
`await pd.fullscreen()` to query. Android hosts register the shared
`PdDeviceWindow` Java bridge to hide system bars without a browser gesture;
the current chord-bank wrapper includes it. Browser fullscreen retains its
permission/gesture requirements. Native desktop commands control the window.

See [Source, sidebar animation, status bar and console behavior](workspace-ui.md)
for JSON arguments and JavaScript equivalents. `javascript` also accepts
`{"clear":true}` and returns its captured output.

`javascript` reads the JavaScript console source with an empty argument. Set its
editable text with `{"source":"pd.print('hello');"}`. Setting text does not run
it. Pass `{"run":true}` to execute the current source, or include both fields
to set and execute it. This uses the same console runner as its Run button on
native and WASM hosts. Unknown fields and invalid types are rejected.

`controls` includes `active_notes` for keyboard widgets, taken from the same
live note array used to paint key highlights. `canvas-view` reads the viewport
origin/size, pan offset and zoom; arguments `home`, `fit` and `reset` reposition
the view without moving patch objects. `toggle-fit` toggles between fit and the
previous zoom/pan, and `unfit` explicitly restores it. The view response includes
`fitted`; repeated explicit `fit` calls preserve the original restore point.
`canvas-pan` takes a JSON `[dx,dy]` displacement in viewport pixels, clamps
scrolling to the document, and clears Fit. Drag with left and right mouse
buttons together to pan. Trackpads retain two-finger scrolling; browser and
Android WebView canvases use one finger to pan and two fingers to pinch to zoom
around their starting midpoint. Two-finger translation does not pan. Single-finger
taps operate patch controls. Pinch updates are coalesced to one per animation frame.
Touch targets use the rendered control bounds at the current zoom and pan,
without minimum-size padding or snapping taps outside the control into it.
`chrome` reads menu/sidebar state with
an empty argument, or sets it with JSON booleans `menu_visible` and
`sidebar_visible`. Hidden sidebar state reports width 0; visible width is 220.

Structural actions: `load`, `add`, `connect`, `disconnect`, `select`, `delete`, `undo`, `redo`, `enter`, `parent`. These reuse the editor command arguments, exactly as the JavaScript binding does. They change the live document; they do not save a file automatically.

Example tool arguments:

```json
{"workspace":"help","action":"example","argument":"else-help-allpass.2nd~-help.pd"}
```

```json
{"workspace":"help","action":"message","argument":"{\"receiver\":\"frequency\",\"selector\":\"float\",\"values\":[440]}"}
```

Example opening is asynchronous: `accepted` means the host accepted it. Poll `title`, `current`, and `console` to check the loaded patch and errors. A clean console alone does not prove musical or GUI behavior is correct.

## Execution and scope

The optional rmcp dependency runs on a dedicated Tokio runtime. A bounded queue (64 requests) bridges to GPUI's application thread, processing at most eight requests per editor tick. Requests time out after five seconds; abandoned queued requests are skipped. The audio callback never handles MCP requests.

The endpoint binds only IPv4 loopback, validates Host headers through rmcp, and rejects browser requests carrying an Origin header. It has no authentication and grants local clients editor control: enable it only for a local development session. It exposes no shell/process execution tool.

Screenshots and direct JavaScript-console execution are not implemented here. Native editor actions, including structural changes, share the same application-thread registry on desktop and Android.

Run `python scripts/test-mcp.py --url http://127.0.0.1:8765/mcp --workspace help` against an existing editor for read-only protocol checks. `--exercise` temporarily replaces the document with an audio/control fixture, tests edits, messages, volume, mute, errors, and concurrency, then restores the prior Pd source and stops DSP. Use a dedicated test workspace for this mode.

## Embedded native hosts and Android

The `mcp` feature depends on `native-host`, independently of GPUI Shell. An embedding application explicitly starts the endpoint once:

```rust
// Enable gpui-pd/mcp in the host Cargo feature set.
let address = gpui_pd::start_mcp(8765)?;
```

The component registers its active editor automatically as `editor` when the workspace is created. Shell sessions additionally retain their named IDs (`help`, `tutorial`, etc.). The registry stores weak references, so it does not keep a closed editor alive. For multiple embedded workspaces the `editor` alias identifies the most recently created one; distinct named shell workspaces remain individually addressable.

For a native Android host, gate startup behind an explicit development setting. After launching the host with the editor open:

```powershell
adb forward tcp:8765 tcp:8765
python scripts/test-mcp.py --url http://127.0.0.1:8765/mcp --workspace editor
```

This forwards the phone's loopback endpoint over USB; no LAN listener is opened. The embedding APK must enable the Cargo feature and call `start_mcp`; merely installing a prior release does not enable it. `start_mcp(0)` returns the assigned port if a fixed port is unavailable.

## WASM/browser relay

Browsers cannot accept inbound TCP connections. The editor instead makes an optional outbound WebSocket connection to a native relay. MCP clients still use standard Streamable HTTP.

```powershell
cargo build --features mcp --bin gpui-pd-mcp
$env:GPUI_PD_MCP_PORT = '8765'
$env:GPUI_PD_MCP_BRIDGE_TOKEN = [guid]::NewGuid().ToString('N')
.\target\debug\gpui-pd-mcp.exe
```

Use the same token to authorize one browser tab explicitly through the browser host module:

```javascript
import {connectEditorMcp, disconnectEditorMcp} from './web/editor-host.js';
connectEditorMcp({url:'http://127.0.0.1:8765/mcp', token:yourToken, id:'browser'});
// When finished:
disconnectEditorMcp();
```

Alternatively open the editor with these query parameters (URL-encode each value):

- `pd-mcp=http://127.0.0.1:8765/mcp`
- `pd-mcp-token=YOUR_TOKEN`
- `pd-mcp-id=browser`

The tab appears as `remote/browser` in `list_workspaces`. Different tabs must use distinct IDs. A duplicate active ID is rejected; one tab cannot take over another. Connections retry after a relay restart, close or reload; stale requests are discarded. Disconnecting removes the remote workspace and fails outstanding requests. The relay limits sessions and outstanding requests, checks bridge tokens, and pings connections to clean up dead peers. Failed WebSocket upgrades also release reserved IDs.

The token is not saved by the bridge. URL parameters do remain in browser history and server access logs; prefer the explicit JavaScript API when avoiding those copies matters. The `/mcp` endpoint continues to reject browser Origin headers; only the token-authorized `/bridge/{id}` route permits browser connections.

A local HTTP editor can use `ws://` through localhost. An HTTPS page may require a trusted `wss://` reverse proxy because of browser mixed-content and local-network restrictions; the relay itself does not provision TLS. Audio still follows browser user-gesture/autoplay rules. The production app should present its normal audio-enable interaction when required.

For a browser on a USB-connected Android phone, forward the desktop relay and static server in the reverse direction:

```powershell
adb reverse tcp:8765 tcp:8765
adb reverse tcp:8080 tcp:8080
```

Open `http://127.0.0.1:8080/` on the phone with the connection parameters above. Keep the native Android endpoint (`adb forward`) and a phone browser connecting to desktop (`adb reverse`) conceptually separate.

## Verification

- `cargo test --offline --features mcp,shell-bindings --lib`
- `node --test scripts/test-mcp-bridge.mjs scripts/test-editor-host.mjs`
- `node scripts/test-mcp-browser.mjs RELAY_URL SITE_URL TOKEN` runs an actual Chrome/WASM editor, exercises live audio and structural editing through MCP, reloads, reconnects and repeats. It requires a staged `dist/`, Chrome and running relay/static servers. No npm packages are needed.

The Android native library and relay were cross-compiled for ARM64. The relay ran on a physical Moto G 5G and passed the same Chrome/WASM editing/audio checks through USB forwarding. That verifies the Android transport; it does not represent a rebuilt Visible Dave APK or an interactive native Android editor test.

The optional **MCP dock tab** provides a request/reply inbox and live editor diagnostics. See [MCP requests and diagnostics](workspace-ui.md#mcp-requests-and-diagnostics) for the `assistant` action and client polling contract.


### Editor screenshots

`pd_screenshot` returns actual PNG **image content**, followed by JSON metadata:

```json
{"workspace":"editor","target":"canvas"}
{"workspace":"editor","target":"window","max_width":1600}
```

`canvas` captures only the Pd document's currently visible scroll viewport,
excluding its toolbars, sidebar and dock. `window` includes the editor menus,
sidebar, dock/chat and visible patch. Both capture rendered UI pixels, not a
new drawing from Pd source. OS title bars, browser chrome, other applications
and the rest of the desktop are outside the capture. The metadata includes
output dimensions, pixel crop, original window dimensions, zoom and scroll
geometry. `max_width` is 128–2048 (default 1600); aspect ratio is preserved.
A hidden/zero-area Pd canvas returns an error rather than an unrelated crop.

The same capture is available through `pd_command` action `screenshot` with
JSON arguments. Native MCP builds enable GPUI Kit's renderer capture support;
non-MCP builds do not gain that dependency. The WASM bridge captures its GPU
canvas through the browser and returns the same image/metadata format.

The embedded desktop assistant receives a canvas image with each question and
can request canvas or full-window images with its `pd_editor` screenshot action.
It receives image content for visual inspection, not a base64 string to read.


### Catalog and lesson guidance

The embedded assistant receives a compact lesson catalog summary with every
question, including available counts, chapter folders, the current lesson and
its neighbors. It can search/browse the entire mounted library, not only the
open document, using `pd_command` action `catalog`:

```json
{"action":"summary","scope":"lessons"}
{"action":"tree","scope":"lessons","folder":"Live Electronics Tutorial"}
{"action":"search","scope":"lessons","query":"oscillator","limit":10}
{"action":"list","scope":"help","offset":0,"limit":30}
{"action":"details","id":"ID returned by list or search"}
{"action":"open","id":"ID returned by list or search"}
{"action":"next","scope":"lessons"}
{"action":"previous","scope":"lessons"}
{"action":"show","scope":"lessons"}
```

Scopes are `all` (default), `lessons`, `help`, and `tests`. `tree` lists direct
child folders with descendant counts. `list`/`search` page through entries in
the mounted sidebar's order; `limit` is 1-100 and `next_offset` indicates another
page. Folder paths and IDs come from the response and preserve every nesting
level. Search covers titles, descriptions, paths, categories and any already
loaded help search text. Read queries neither change visible filters nor fetch
patch packs. `details` also includes existing catalog metadata (recorded sound,
load/interaction test results and file dependencies, when available).

`open`, `next` and `previous` select one document through the normal host path;
the sidebar follows it. External clients should poll catalog `state` or `title`
until it loads. The embedded assistant waits for the selected ID before reading
its source. `show` opens the visual catalog and resets its filters to the given
query and lesson/test scope; folder-specific discovery remains available through
`tree`/`list`. The existing `help` action is also available to the assistant for
Vanilla/ELSE/Cyclone filters and timed catalog playback.

The MCP tab's **Lessons** prompt suggests a chapter overview and a first lesson.
The assistant uses the actual catalog IDs, source, controls, screenshots and
console to explain a lesson, distinguishing recorded tests from unknown results.
It does not automatically play through the whole library merely because the
user asks for an overview. No upstream lesson files are modified by browsing.


Guided navigation uses the virtual pointer. Embedded `catalog open`, `next` and
`previous` reveal the actual sidebar entry or catalog card, obtain its clipped
rendered bounds, animate a window-space pointer to it, show a pressed state,
activate the matching UI action, and wait for the requested document. A window
image of the visible selection is supplied to the assistant before it inspects
the newly opened patch. Legacy `example` jumps cannot bypass this path in the
embedded assistant.

For external MCP clients the same explicit sequence is available:
`catalog {"action":"prepare","id":"..."}`, then
`catalog {"action":"target","id":"..."}` to read measured bounds/point;
move `agent-pointer {"space":"window","x":...,"y":...,"pressed":true}`
inside that target, then `catalog {"action":"activate","id":"..."}`.
Activation rejects a hidden target, an unpressed pointer or a pointer outside
the target. `agent-pointer` defaults to `space:"canvas"` for patch coordinates;
`space:"window"` addresses the whole editor UI without taking over the OS mouse.
The global pointer is drawn above the dock and other UI overlays.

### Fresh assistant sessions

The embedded assistant loads [checked-in instructions](../src/prompts/assistant.md) when creating a conversation. Every question includes fresh editor source, controls, console, audio levels, catalog summary and a visible-canvas image when available. MCP initialization also publishes navigation and verification guidance for external clients. A fresh session does not inherit previous conversation history, preferences or lesson progress. Specialized lesson playbooks can supplement the always-loaded pointer and verification rules.

Enter sends in the MCP chat composer; Ctrl+Enter inserts a new line. **Show me around** immediately sends that request.

**Show me around** tours the current patch, revealing offscreen regions and pointing out its interactive controls without activating them. It enters relevant subpatches, explores nested controls and processing flow with the virtual pointer, and returns to the starting canvas. It does not switch lessons. The [patch-tour skill](../src/skills/gpui-pd-patch-tour/SKILL.md) is compiled into the embedded assistant instructions and MCP initialization guidance, so new sessions receive this meaning automatically.

Best fit: `canvas-view` with `fit` (or `best-fit`) chooses the largest scale containing the whole patch, filling one viewport axis with a 12px margin on each edge. It can enlarge small patches and responds to viewport resize while fitted. `unfit` restores the previous view. JavaScript exposes `pd.fit()`, `pd.unfit()` and `pd.canvasView()`. Tours preserve the current zoom and pan smoothly; they do not automatically fit or jump home.

### Device read aloud and cancellation

The MCP chat has an opt-in Read aloud toggle using the device speech engine (`lector-tts`, MIT). No speech API key or cloud request is added; installed voice availability depends on the device. The setting lasts for the running app. `speech` reads state or accepts `{enabled:true}`, `{action:"speak",text:"..."}` and `{action:"stop"}`. `narrate` accepts plain text after placing a visible virtual pointer. External clients poll `speech.speaking` before moving to the next region. The embedded assistant narrate tool moves/reveals its x/y target, speaks, and waits for the completion callback. Ordinary non-tour replies are read on completion.

`assistant-stop`, the chat Stop button, and the active Virtual pointer status-bar button stop speech, cancel the assistant turn, clear the pointer/reveal target, and prevent pending tour operations. The pointer status shows canvas/window coordinates and speaking state. JavaScript exposes `pd.speech(options)` and `pd.stopAssistant()`.

Android WebView does not expose Web Speech on all devices. Trusted WebView hosts can include [PdDeviceSpeech.java](../scripts/pd-shell/PdDeviceSpeech.java), register it as `web.addJavascriptInterface(speech, "PdDeviceSpeech")` before loading the local application, and declare the `android.intent.action.TTS_SERVICE` package-visibility query. The WASM speech backend detects this bridge and polls the Android completion state while holding the virtual pointer. Stop it on activity pause and close it on activity destruction. Native Rust Android hosts continue using the device-TTS crate directly. Without Web Speech or this bridge, enabling Read aloud reports an availability error instead of starting a stuck narration.

The Window > MCP panel is available whenever MCP is enabled in the app, even before a bridge connects. Its header shows Not connected until a client connects. Panel availability does not imply that an assistant is connected; apps explicitly built/configured with MCP disabled still hide/disable the panel.

### Desktop-backed Android assistant

An authorized browser bridge gets a lazy, separate Codex conversation on the desktop. New questions submitted in its MCP panel are handled automatically; replies stream back. Context, screenshots, tools and device narration are scoped to that remote workspace and socket generation. No ChatGPT sign-in credentials are sent to the phone. Pre-connection requests are cancelled rather than replayed. Disconnect and Stop cancel the turn; every subsequent guarded tool call checks that its phone request is still waiting.

For a USB-connected debug Android WebView, run `node scripts/connect-android-assistant.mjs --serial SERIAL --package APPLICATION_ID --info-file /path/to/.mcp-runtime.json --watch` with `GPUI_PD_MCP_BRIDGE_TOKEN` matching the desktop relay. The connector uses ADB reverse to the loopback relay and watches for app reload/restart. It keeps the token in the running page rather than application assets or URL parameters. Keep the desktop relay, connector and USB connection running. The assistant starts using Codex only after a new phone question is submitted.

### Visible assistant references and editing

`agent-reference` reads the active reference state, accepts `{objects:[current canvas indices]}` or `{ids:[stable control IDs]}` or `{x,y}`, and accepts `clear`. It highlights actual controls with transparent yellow independently of selection and shows canonical live Source-tab records with line numbers. GOP controls without a file line are explicitly labeled runtime control source. `wire-geometry` validates a wire and returns measured outlet/inlet coordinates. `agent-wire` previews that wire to the current pointer; `clear` removes the preview. Stop clears highlights, snippets and uncommitted previews. JavaScript exposes `pd.reference(options)`.

The embedded assistant and desktop-backed phone assistant always animate connect/disconnect outlet-to-inlet before committing. Each object add/edit/delete is revealed at its actual position. `edit-object` accepts `{index,text}`. Assistant whole-source replacement is rejected; manual Source-tab editing and the underlying programmatic source API remain available. The checked-in visible-editing skill is included in fresh embedded sessions and MCP initialization guidance.


Assistance timelines are controlled through `pd_command` action `assist`. See [assistance recording and replay](assists.md) for shared MCP/JavaScript controls and current limitations. Chat and tour controls now live in the Assistant dock; MCP shows connection diagnostics.

### Activity-aware recording

`just record-assist-android-no-wait filename.mp4 "prompt"` trims idle video and retimes the assist. See [building](building.md) for raw files and edit maps. Assist activity metadata records wall and replay times for pointer, narration and model-wait state. `user-pointer` accepts window coordinates `x`, `y`, `width`, `height`, `pressed`, `visible` and `kind`; an empty argument hides it and `state` queries it. It renders purple during recording and replay. Browser capture accepts trusted events only while recording.

### Editor toolbar and status bar

MCP action `chrome` accepts `{"toolbar_visible":false,"statusbar_visible":false}`; an empty argument queries visibility. JavaScript uses `pd.chrome({toolbar_visible:false,statusbar_visible:false})` or `pd.chrome()` to query. Set either field to `true` to show it again. Hiding the status bar also suppresses the automatic pointer/speech status row. Android assist recording recipes hide both and restore their prior states on success, interruption or failure.

`pd.chrome({dock_visible:false})` (MCP `chrome` with the same JSON) suppresses the dock, including automatic console reveals. Set `dock_visible:true` to restore its display. Android assist recordings hide the dock and restore its open state and selected panel afterward.

### Native narrated recording

Read aloud defaults on and initializes a device voice lazily. Spoken text appears in a reusable transient blue annotation and disappears at speech completion. Model waits display Thinking... near the current region. These annotations do not change saved Pd source or object indices, and their transitions are captured for offline replay.

For the native embedded assistant use `assistant` with `{action:"ask",prompt:"..."}`, then inspect the `chat` state with an empty argument. `send` queues the external-client inbox and does not start the native model. `just record-assist-native filename.mp4 "prompt"` uses the native ask path and saves the full prompt and replay timeline.

Narration annotations use plain spoken text without a label in the virtual-pointer blue (#2563eb). Native no-wait recording preserves raw video and activity, writes an edit map, and retimes the assist; keyboard and scroll activity are included without storing typed text.

Document header visibility: `chrome` accepts `{"document_header_visible":false}`
to hide the patch-name/description/three-dot strip. Set it to `true` to restore.
JavaScript uses `pd.chrome({document_header_visible:false})`; query with
`pd.chrome()`. This is separate from the native window title bar and toolbar.

`fullwindow` controls borderless windowed mode independently of `fullscreen`.
Use `{"enabled":true,"fullwindow_controls":true}` or query with an empty
argument. `chrome` accepts `{"fullwindow":true,"fullwindow_controls":false}`.
Desktop controls float at the top right; no title/menu strip is added. See the
[workspace guide](workspace-ui.md#full-window-mode) for shell integration.

Android assist recordings retain full replay metadata. If a stopped timeline exceeds the MCP bridge response limit, the USB recording script exports it in bounded chunks from the same application-owned debug WebView (`scripts/export-android-assist.mjs`), then applies the normal no-wait edit. The recorder preserves the raw MP4 and raw assist timeline. This fallback needs the debug WebView bridge used by the Android recording workflow.
