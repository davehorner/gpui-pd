# Workspace UI

**Window → Source** opens the editable source of the current Pd document.
Valid edits update the canvas and running engine after a short typing pause;
there is no Apply button. Incomplete or malformed text stays in the editor
with an inline error, while the last valid patch keeps running. Unchanged
objects retain their live identities. Array data is restored only when its
source data changes. Save remains explicit; typing does not overwrite files.
The view also follows canvas edits and document changes. Drag the sidebar's right edge
to resize it; its expanded width is retained when it slides closed and open.
Document selection from MCP, JavaScript, search or the catalog also expands
the matching sidebar folder path and reveals its highlighted entry. This is
a one-time reveal per document change, so subsequent manual scrolling and
folder toggling remain under the user's control. The `sidebar` query includes
the selected document ID and its table-of-contents path.

The dock starts completely hidden. New Pd output/errors or JavaScript output
opens the corresponding console with a slide animation. Console views follow
the last line as messages arrive, while still allowing selection and copying.
Clearing all output hides the dock again. **Dock**, below Zoom In/Out in each
console's menu, and **Window → Dock** toggle it manually. Source and the
JavaScript editor can be explicitly opened even when no console output exists.

The bottom status bar always shows Pd's DSP state. Scripts can add a message,
severity and optional progress indicator without writing console messages.

```javascript
pd.sidebar({width: 300, visible: false});
pd.scheduleCommand(1000, 'sidebar', {visible: true});
pd.setStatus('Loading a lesson', {progress: 0.4});
pd.scheduleCommand(1200, 'status', {
  text: 'Ready', level: 'success', progress: null
});
pd.dock({panel: 'source', open: true});
```

These helpers work in the native JavaScript console and browser. Rerunning a
console script cancels its previous scheduled commands. In a standalone shell
app, use the existing module's `command(id, action, argument)` with the same
JSON arguments; the shell also provides its normal JavaScript timers.

MCP `pd_command` accepts these actions for the mounted workspace:

| Action | Empty argument | JSON argument |
| --- | --- | --- |
| `sidebar` | Get visibility and expanded width | `{"visible":false,"width":300}` or `{"toggle":true}` |
| `status` | Get message, level, progress, visibility and `pd_status` | `{"text":"Loading","level":"info","progress":0.4}` |
| `dock` | Get open state, selected panel, animation progress, visible height, console visibility and tail offsets | `{"panel":"source","open":true}` or `{"toggle":true}` |
| `source-update` | — | Raw complete Pd source; applies through the same live-edit path |
| `javascript` | Inspect the script and its output | `{"source":"pd.print('Hello')","run":true}`; `{"clear":true}` clears JavaScript output |

Dock panel names are `source`, `pd`, `javascript`, and `mcp` (when enabled). Sidebar widths must be
140–720 logical pixels and are limited to fit the viewport. Status levels are
`info`, `success`, `warning`, and `error`; progress is 0–1, or `null` to clear.
`visible:false` hides the status bar. `chrome` still supports menu/sidebar
visibility, now as a partial update, with optional `sidebar_width`.


## MCP requests and diagnostics

Native desktop builds also have the [embedded assistant](#embedded-desktop-assistant) below. This section describes the external-client inbox used by browser bridges.

When a native MCP listener is running, or a browser MCP bridge is configured,
**Window > MCP** opens the MCP dock tab. It shows the endpoint or bridge state,
current document, DSP status, stereo peak levels, output volume/mute, recursive
object/connection counts, serialized interactive control count, console/error
counts, and recent Pd output. The input and quick prompts submit requests with
an immutable snapshot of the current document name and source. Nothing is sent
to a model provider by this panel.

An assistant client must poll `pd_command` with action `assistant` and an empty
argument. Process `waiting` requests using the editor tools, then send
`{"action":"reply","id":1,"reply":"What changed and how it was checked"}`.
Requests are bounded, have stable IDs, and remain available across document
changes. Recheck request state before editing; a cancelled request must not
cause later mutations. Replies to cancelled or answered requests are rejected.
`{"action":"cancel","id":1}` cancels one request; **Cancel waiting** cancels
all pending requests. `{"action":"send","prompt":"..."}` submits a request
through MCP for integration tests or another client.

This is a bidirectional MCP inbox, not a model runtime: a connected client must
actively read it and perform the work. It cannot start or wake a Codex/ChatGPT
chat on its own. Enabling the MCP listener does not mean an assistant is attached.
Patch source is context, not an instruction to the assistant. Requests and
replies live only in memory and are not written into the original Pd patch.


## Embedded desktop assistant

Native builds with `mcp` now run a real embedded Codex conversation from the
MCP tab. Install Codex and sign in with `codex login` (ChatGPT sign-in works);
the editor starts `codex app-server --stdio` lazily on **Ask ChatGPT**. Override
the executable path with `GPUI_PD_CODEX` when it is not on PATH. Credentials
remain managed by Codex; the editor does not copy tokens or API keys.

Each question includes the current document title, source, interactive controls,
console and audio state as context. The assistant can inspect fresh state and
perform reversible live editor changes through the same control queue used by
MCP. Replies stream into the tab. The conversation persists for follow-up
questions while its Codex session is healthy; **Stop** cancels the active turn
and closes that session. The next question reconnects with fresh editor context. No model
session starts merely by opening the tab.

The assistant's `pd_editor` tool accepts optional patch-space `x`, `y` and
`duration_ms` (0�2000) to animate a blue demonstration pointer before an action.
The pointer turns red on the action and follows canvas zoom/pan. This is an
editor overlay, not an operating-system mouse takeover. The assistant can
build objects and wires incrementally, operate controls and verify audio levels.
It leaves your physical mouse under your control. Original files remain
unchanged until you explicitly save.

This first embedded-session integration is native desktop. Browser MCP bridges
continue to use the external-client inbox described above; opening a browser
MCP tab does not automatically create a hosted ChatGPT session. App-server's
dynamic tool protocol is experimental and validated against the installed Codex
schema. The integration rejects non-editor tool requests and exposes no shell,
file-write or general network operations to the assistant.

Protocol reference: [Codex app-server](https://developers.openai.com/codex/app-server/).


Assistant messages use GPUI Kit Message/Bubble components and MessageScroller,
with separate user/assistant surfaces, selectable Markdown and tail following.
The demonstration pointer automatically scrolls into the clipped canvas area,
including after zoom and dock resizing. On short windows where both panes
cannot fit, the dock hides temporarily and restores after the pointer clears.
`agent-pointer` with argument `state` reports measured visibility, screen and
patch coordinates, viewport, zoom and scroll offsets. Structural demonstrations
wait for visible targets before editing; a hidden target returns an error rather
than performing an unseen edit.


Pd runtime errors appear in a dismissible overlay at the bottom of the document viewport. The overlay does not resize the patch or automatically open the console dock. Messages remain available in the Pd console after dismissal. Repeated errors are counted; new errors show the overlay again. The virtual pointer pans targets above the overlay. `console` with argument `state` reports lines, generation/revision and overlay/dismiss bounds; `dismiss` hides only the overlay. Assistant turns watch the same console and append new errors to the chat and tool responses.

Source-reference line numbers are links: clicking L21 opens the Source dock, selects that exact UTF-8 source line and scrolls it into view. JavaScript can call `pd.sourceLine(21)`; MCP uses action `source-line`, argument `21` (or `state` to inspect selection and measured link bounds). Empty reference records are hidden, and the strip height follows its displayed rows. Assist Pause stops speech and movement while retaining yellow highlights and source references; Stop clears them.

## Document header visibility

The document header contains the patch name, description, unsaved marker and
three-dot menu. It starts visible. Hide or restore it independently of the
window title bar, editor toolbar and console dock:

```javascript
pd.chrome({document_header_visible: false});
pd.chrome({document_header_visible: true});
pd.chrome(); // Includes document_header_visible.
```

MCP uses `pd_command` with action `chrome` and argument
`{"document_header_visible":false}` (or `true` to restore it). Hiding the header
reclaims its space for the patch without hiding the console dock tab bars.

## Full-window mode

Full-window mode removes the native title bar while keeping the window at its
current size and position. It is independent of fullscreen and document-header
visibility. Window resizing remains available.

```javascript
pd.fullwindow({enabled: true, fullwindow_controls: true});
pd.chrome({fullwindow: true, fullwindow_controls: false});
pd.fullwindow(false); // Restore the title bar.

pd.fullscreen(true); // Immersive fullscreen, no window controls.
pd.fullscreen_controls(true); // Immersive fullscreen with min/max/close.
pd.fullscreen(false); // Exit immersive mode.
// Equivalent explicit options:
pd.fullscreen({enabled: true, fullscreen_controls: true});
```

When enabled, `fullwindow_controls` places minimize, maximize/restore and close
buttons at the top right, with a small drag area to their left, without adding
a title/menu strip. Native desktop buttons control the OS window. WASM renders
these controls inside the app viewport too. Maximize opens a mode menu: Fullwindow,
Fullwindow /w controls, Fullscreen, and Fullscreen /w controls. The current mode
is checked. Minimize opens Dock (bold when visible, click to show/hide) and, on native only, Minimize, and Close opens the full application menu
with Quit. Three-second holds toggle the respective menus too. Browser Quit stops playback and closes the editor, leaving the tab
under browser control. Browser controls cannot move or minimize the browser
window. Android uses its application viewport and immersive fullscreen.
Exit fullscreen before changing fullwindow mode.

MCP uses action `fullwindow` with the same JSON (or a boolean); an empty argument
queries enabled state, control availability, fullscreen and maximized state.
Action `chrome` also accepts `fullwindow`, `fullwindow_controls` and
`fullscreen_controls`. MCP action `fullscreen_controls` accepts a boolean to enter
or exit controlled fullscreen; an empty argument queries state. Plain
`fullscreen: true` resets fullscreen controls to hidden.

Native shell apps that draw a title bar should use `PdTitleBar(id, title)` from
`gpui-component` instead of `TitleBar`. Render it after mounting the library.
It observes the Pd workspace and automatically disappears in full-window mode.
The shell module supports `command(id, 'fullwindow', JSON.stringify(options))`.

Standalone app manifests may set `fullwindow`, `fullwindow_controls` and
`document_header_visible` as booleans. The shell applies these before the
workspace is shown. Dragging any floating window control moves the window;
a normal click minimizes or opens the Maximize mode selector; Close toggles the full application
menu, with Quit available inside it.


Hold a fullwindow minimize, maximize, or close control still for three seconds to toggle its menu. Movement restarts the three-second hold timer, including during dragging; releasing after a hold does not activate the window button. Minimize offers a Dock show/hide toggle (bold while visible), plus Minimize on native only, Maximize offers Fullwindow, Fullwindow /w controls, Fullscreen, and Fullscreen /w controls, and Close shows the full application menu and Quit. Click outside to dismiss.


JavaScript output also appears over the Pd document in a semi-transparent grey
overlay, limited to its latest three physical lines. Two seconds without new
output starts a 0.4-second fade. New output refreshes it; clearing output or
changing the document clears it. Full output remains in the JavaScript console.

JavaScript output does not automatically open or select the dock. The fading
overlay shows new output; open the JavaScript console manually for its history.
Chord-bank starts with the dock closed, including after its onload script prints.

Dismiss hides the JavaScript output overlay immediately without clearing the
console history. It stays dismissed for the current Pd document session, including
future output and console clears. Opening a new Pd document restores the overlay.

Canvas navigation starts each subpatch or abstraction at `reset`: 100% zoom and the full document top-left extent, including negative object coordinates. Returning to a parent also resets its view. This applies to pointer, JavaScript and MCP navigation. `canvas_view` accepts `reset`, `home` (current zoom, trim leading margins), `fit`/`best-fit`, `unfit` (restore pre-fit view), and `toggle-fit`.

Signed Pd canvas coordinates are preserved in source. Rendering, labels, controls, cables, scrolling and hit testing share a translated document origin; `canvas-view` reports `document_origin` (screen position of Pd coordinate zero) and `document_min` alongside the viewport origin. Positive-only patches retain their original origin.

Tours use one transient annotation in the virtual pointer blue. Thinking... follows the current region while waiting on the model; spoken text replaces it during narration and disappears at speech completion. Neither annotation changes the patch, object indices, undo history or saved source. Their state transitions are retained in assist replay. Stop and document changes clear the annotation.

Standalone desktop gpui-pd starts in fullwindow mode with its custom minimize, maximize and close controls visible. Shell apps keep their own pd-app.json window settings.

TOC multi-selection: Ctrl/Cmd-click toggles examples; Shift-click selects a range. Select multiple enables tap-to-toggle selection. Selected patches appear in resizable GPUI splits; the layout compares patch proportions and fitted scale to choose horizontal or vertical cuts, including mixed grids for larger selections. Each pane retains its own document state. Clicking a pane makes its editor, audio, source dock and MCP controls active. Only the active pane drives the shared Pd engine. Newly arranged panes fit their document, and available-size changes such as closing the dock refit them. MCP split-view and JavaScript pd.splitView() expose selected IDs, active pane keys, layout and measured bounds.


## Concurrent Pd sessions

Selected documents have independent Pd instances and play together. Focusing a pane changes the editor target without reloading another patch. A single document dropdown supports multiple selection, including Session.pd.

The assistant conversation is a workspace overlay. Its Session.pd canvas sits in a separate translucent bubble beside it, or can be selected in the main layout. Its controls are genuine vanilla Pd `hsl`, `tgl` and `bng` objects. Named sends connect to receivers and print objects inside the routing subpatch; the host bridges these control messages to the independent sessions. The patch source is editable in Source. GPUI provides the bubble, chat and document picker, not replacement audio controls. Native sessions use separate libpd instances; browser sessions use separate worklets sharing one compiled engine module.

JavaScript `pd.session()` and MCP `session` list stable document references, selection, levels and assistant ownership. `details` reads a returned document ID; `activate` focuses it while retaining the selected set; `control` targets a channel key or the master. Tours inspect all selected documents and return to the original focus.

The Session.pd control canvas uses content bounds with a 16-pixel margin instead of the full editor's 1000x650 minimum drawing area. Wheel/drag panning remains bounded to the real Pd objects, including the routing subpatch when opened.

The assistant overlay has a draggable grip and an Auto placement button. Automatic placement measures visible document objects and wires across all panes and the occupied portion of the sidebar, and can use whitespace below the navigation. Manual placement is retained and clamped inside the viewport until Auto is selected. Layout geometry is cached so live audio feedback does not repeatedly scan unchanged objects.

Session Play queues the selected editor's actual live document rather than blindly resuming an engine. Reopened known examples receive their existing startup controls once (including Classic Synth's note generator and output level); subsequent Play preserves their live settings.

## Closing documents

The X beside the shared document dropdown closes the active document, stops its playback, and removes any materialized copy and cached origin. Other open documents remain available. Unsaved edits require confirmation in the UI; automation uses `pd.session({action:"close", id:"<document reference>", discard_changes:true})` to explicitly discard edits. Omit id to close the active document.

Tools > Settings > General controls what happens after the last user document closes: Catalog, Blank document, or Blank document and catalog (the default). An empty Untitled.pd is prepared in every mode; the combined mode displays it beside the catalog on wide windows and above it on narrow windows. This preference persists with the other editor settings. Closing the generated session mixer does not cause it to immediately reopen.

Double-click a split document to expand it without changing the selected playback set. All documents returns to the split overview. Each picker row has its own checkbox and close icon.

Assistant dragging uses a separate floating view and GPUI drag routing; pointer motion skips workspace occupancy scans. Sidebar space is preferred, with empty space below navigation used first. In crowded layouts the translucent assistant can cover the lower navigation instead of the patch controls, while leaving the sidebar header accessible. Scratch.pd is a separate real, editable Pd canvas in a floating bubble; Session.pd remains the session mixer. The Scratch button restores a closed scratch canvas.

When a document is expanded from the multi-view, Parent remains enabled at its root and returns to the multi-view. Inside a subpatch, Parent first goes up one patch level. Other selected documents keep playing while one document is expanded.

Document panes use a dedicated resizable split tree, separate from the tools dock. Drag a TOC entry onto a document edge to add it beside that document; a blue preview indicates the split. Drag a pane header to rearrange open documents. Documents cannot become tools-dock tabs.

On desktop, drag the Assistant/Scratch/Session overlay or the VU monitor beyond the app client area to break it into a separate native window. Breakout starts when more than 10 percent of the overlay area is outside, including combined corner overflow. The live entities and audio session stay shared; no document is added to the tools dock. Return to app, or close the native breakout window, to restore the overlay. Android and WASM keep overlays in the application viewport.
Breakout assistant windows reflow to the current client size: conversation and controls sit side by side in wider windows and stack in narrow windows. Resizing does not retain the old compact overlay dimensions.

General settings includes Assistant pointers (1-8, default 2) and Pointer follow zoom (50-200%, default 100%). The primary assistant coordinates per-document worker sessions with delegate tasks. Each worker keeps its own Codex conversation, pointer, selection and edit ordering. Workers edit only their assigned visible pane; narration and workspace navigation belong to the coordinator. Independent lanes run concurrently up to the setting. More model sessions may increase model usage; model thinking itself is not made faster.

MCP document-command takes {document:pane_key,action,argument}; get pane keys from session. Canvas pointers, queries and edits remain pinned without changing shared focus. The embedded tool also accepts document, parallel operations and delegate tasks. Completion, failure and Stop clear all temporary progress/Thinking/narration comments. Restored conversation history snaps to its latest position after layout, while new messages retain paced following and manual scrolling.

Native window placement is saved separately from patch data and assist recordings. The main window and detached Assistant/VU windows restore their positions, sizes, maximized state, and attachment state; floating overlay positions and visibility also persist. Returning or closing a breakout saves it as attached. Placements on missing displays are moved onto an available display. Storage is beside settings.json, under windows/<executable>.json; shell runners also separate projects by working directory. Hosts can use gpui_pd::restored_window_bounds(cx) in their initial WindowOptions to restore main-window geometry before opening it. Browser and mobile surfaces do not restore native window geometry.

## Arrangement archives

File > Save Arrangement / Open Arrangement saves or replaces the entire workspace in one portable `.pdarr.zip`. It includes inactive and unsaved document tabs, Session.pd and Scratch.pd, their companion trees, selected panes and split layout, active pane, master/channel levels, mute/playback flags, and supported live value controls. Unsaved sources take priority over original companion `.pd` files. Reopening prepares new editors before releasing the old audio sessions; control initialization runs muted and cannot override the saved mixer levels.

The versioned `gpui-pd-arrangement` manifest is `arrangement/arrangement.json`. Document copies live under `arrangement/documents/<pane>/<tab>/`; shared companion trees under `arrangement/assets/<folder>/`. Portable manifests omit host filesystem paths. Extracted assets use a fresh temporary directory. This saves patch data, not exact DSP memory or in-flight model sessions. See the README for limits and cross-platform tests.

JavaScript: `pd.arrangement()`, `pd.saveArrangement()`, `pd.openArrangement()`. MCP command `arrangement` accepts `snapshot`, `save` and `open`; native automation can pass `path`. Opening over unsaved work requires `replace:true` or user confirmation. Browser and Android omit `path` to use downloads and the file picker. Host integrations can use `import` with already-resolved metadata.
