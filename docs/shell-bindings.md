# Embedding Pd in a GPUI Shell JavaScript application

The `shell-bindings` feature registers a native `PdWorkspace(id)`
component and a `gpui-pd` JavaScript module. The `gpui-pd-shell` binary uses the
standard GPUI Shell CLI and component catalog, with this adapter added. It
supports `dev`, `check`, `types`, and `bundle`. This adapter currently targets
native desktop; it is not the browser AudioWorklet API.

Build/install the host once from this checkout:

```
cargo install --path . --features shell-bindings --bin gpui-pd-shell
gpui-pd-shell dev -d path/to/javascript-app
```

Application changes are JavaScript-only and hot-reload without Rust builds.
The stock gpui-shell executable does not contain the Pd component.

The [workspace UI API](workspace-ui.md) controls sidebar animation/width,
the Pd status bar, and the Source/console dock from shell JavaScript or MCP.

With the host's `mcp` feature enabled, a JavaScript app can expose its live
workspaces through localhost MCP without an environment-based startup wrapper:

```js
import { startMcp } from 'gpui-pd';
const url = startMcp(0); // Free port; returns http://127.0.0.1:PORT/mcp
console.log(url);
```

Call it once during app initialization. Repeated calls return the active
endpoint, including after JavaScript hot reload. It controls the mounted
`PdWorkspace` instances; it does not create another audio engine. Build the host
with `shell-bindings,mcp` (plus the extensions your app needs). A host built
without `mcp` returns a clear error. See [MCP tools](mcp.md) for client setup.
If `GPUI_PD_MCP_INFO_FILE` is set, startup writes URL, PID and version there for
local discovery; this file contains no bridge credentials.

```js
import { View, div } from 'gpui-kit';
import { PdWorkspace } from 'gpui-component';
import { mountLibrary, dispatch, command, dispose } from 'gpui-pd';

// In init/a task: obtain the library using the shell's capability-checked
// filesystem/network APIs, then supply plain data to the native binding.
mountLibrary('editor', JSON.stringify(manifest), JSON.stringify(Array.from(bytes)));
dispatch('editor', 'example', manifest.examples[0].id);

// In render(): build a fresh element; the native workspace remains retained.
div().size_full().child(PdWorkspace('editor').size_full());

// In an event or task:
const patch = JSON.parse(command('editor', 'snapshot', ''));
dispatch('editor', 'play-example', '');
dispatch('editor', 'stop', '');
// Before deliberately retiring an editor session:
dispose('editor');
```

The manifest has `examples` (the existing Example schema) and `files` with
`path`, `offset`, `length`. File paths must be relative beneath `/pd/`;
traversal, drive paths and invalid byte ranges are rejected before mounting.
The binding does not grant arbitrary filesystem reads. Scripts obtain bytes
through their declared shell capabilities. Library bytes are limited to
32 MiB; IDs are limited to 64 ASCII letters/digits/underscores/hyphens. Each
host process supports up to 32 named sessions and 64 queued commands per
session before first render.

Sessions retain their native workspace/audio across redraws and script hot
reload. Re-mounting the identical library is idempotent. A different library
requires a different ID or disposing the old session first. Dispose stops
audio and releases the retained workspace; rendering that ID again requires
mounting it again. Process exit releases all sessions.

The application supplies the script title bar (`TitleBar.new()`) and its icon
assets; the Pd workspace fills the content area beneath it. Shell asset URLs
resolve against the application directory. The tutorial application includes
the necessary Lucide icons and their license.

Catalog categories such as `Live Electronics Tutorial / 01-Pd.Quickstart`
produce a separate sidebar section and chapter. All lesson selection remains
normal native editor behavior. The adapter disables the editor's nested shell
tools panel because the outer shell already owns the script runtime; its Pd
and JavaScript console docks remain available and start collapsed.

Standalone apps can hide the Pd menu and sidebar through their library manifest:

```js
const manifest = {
  window_title: 'Chord Bank',
  menu_visible: false,
  sidebar_visible: false,
  files, examples,
};
mountLibrary('chord-bank', JSON.stringify(manifest), JSON.stringify(bytes));
```

Both visibility options default to `true`. They apply when that workspace is
first created, and remain scoped to that session. The application still supplies
its normal shell title bar and window controls. Pd editing, audio and dock
consoles remain the embedded editor's native components.

`check` validates the initial script description; asynchronous loading must
also be verified in a running app. The native adapter has a synchronous silent
patch smoke check and unit tests for exports and invalid library inputs.

For the repository Live Electronics Tutorial Part 1 library, build with `--features shell-bindings,ext-else`. See [the source allowlist and compatibility limits](ext-else.md).

Catalog categories can contain any number of ` / `-separated folder levels. The workspace renders them recursively with stable folder identities, collapsed by default. A single named catalog section supplies the sidebar title; otherwise it is Pure Data. File and DSP actions are available from Pd menus, without a separate workspace toolbar.
