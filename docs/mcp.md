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
