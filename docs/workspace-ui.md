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
```

When enabled, `fullwindow_controls` places minimize, maximize/restore and close
buttons at the top right, with a small drag area to their left, without adding
a title/menu strip. The buttons are available in native desktop hosts. Browser
and Android hosts already render into their application viewport; they cannot
remove browser chrome or offer desktop OS window buttons. Use fullscreen for
browser/Android immersive mode. Exit fullscreen before changing full-window mode.

MCP uses action `fullwindow` with the same JSON (or a boolean); an empty argument
queries enabled state, control availability, fullscreen and maximized state.
Action `chrome` also accepts `fullwindow` and `fullwindow_controls`.

Native shell apps that draw a title bar should use `PdTitleBar(id, title)` from
`gpui-component` instead of `TitleBar`. Render it after mounting the library.
It observes the Pd workspace and automatically disappears in full-window mode.
The shell module supports `command(id, 'fullwindow', JSON.stringify(options))`.

Standalone app manifests may set `fullwindow`, `fullwindow_controls` and
`document_header_visible` as booleans. The shell applies these before the
workspace is shown. Dragging any floating window control moves the window;
a normal click keeps its minimize, maximize/restore or close action.


Hold a fullwindow minimize, maximize, or close control still for three seconds to toggle its menu. Movement restarts the three-second hold timer, including during dragging; releasing after a hold does not activate the window button. Minimize offers Zoom Out (reduce patch zoom and hide the dock), Maximize exposes the existing application menus horizontally, and Close offers Quit. Click outside to dismiss.
