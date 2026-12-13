# Embedded app packaging

The Pd shell app template uses independent help, media and MCP options:

```text
just package windows help-none media-none mcp-off
just package web default media-none mcp-off
just package windows default media-gstreamer-bundled mcp-on
```

The template's `PACKAGING.md` describes all target recipes and its
`PACKAGE-SIZES.json` records measured bytes. Config can independently select
`help.vanilla`, `help.else` and `help.cyclone`. Overrides use `help-` prefixes:
none, vanilla, else, cyclone, vanilla-else, vanilla-cyclone, else-cyclone, all.

Media choices are `media-none` (default), `media-gstreamer-system` (native
support requiring an installed runtime), and `media-gstreamer-bundled` (curated
Windows runtime). Normal Pd audio remains available without GStreamer.
Web/Android WebView/iPhone WebKit outputs require media-none. MCP can be omitted
with mcp-off; native builds then omit its Cargo feature/server.

Help assets and DSP implementations are separate choices. ext-else/ext-cyclone
select reviewed native objects; the template's committed WASM engine currently
contains vanilla plus ELSE keyboard support. Help does not implement externals.

Custom shell hosts can omit the standalone core example library:

```text
cargo build --locked --release --no-default-features --features shell-bindings,ext-else,mcp --bin gpui-pd-shell
```

The embedding app supplies selected examples, companion assets and help metadata.
No-help builds carry no help metadata/search. Native PdWorkspace receives a
`help_metadata` JSON string. Browser initialization is:

```javascript
await wasm.default();
wasm.configure_library(JSON.stringify(manifest.examples), manifest.help_metadata);
attachEditor(wasm, {mcpEnabled: false});
wasm.run();
```

This replaces the standalone catalog and prevents implicit Vanilla help entries.
The optional metadata includes selected help search and test evidence. Host
library assets still supply the unchanged help patches and companions. Required
runtime abstractions and license notices remain included. Packaging cannot strip
assets or features already compiled into an arbitrary prebuilt host.

Local release snapshots on 2026-12-13: UI WASM decreased from 22.96 to 14.21 MiB;
engine WASM remains 1.22 MiB. Native host is 38.50 MiB with MCP, 36.82 without,
versus 64.56 MiB for the preceding host with embedded assets. No-help/media-none/
MCP-on Windows ZIP is 15.67 MiB; web directory 15.80 MiB, web ZIP 5.97 MiB,
unsigned Android APK 15.80 MiB. Help-all web ZIP is 16.93 MiB. These compare local
builds, not public releases or store download sizes. Mac/Linux/iOS are unmeasured.

Further available controls are excluding unused app samples, omitting help sets,
MCP and unused native DSP extensions. Symbols/development SDK files are already
excluded. See [Optional GStreamer](media-gstreamer.md) for decoder boundaries.

Help is downloaded by default. The only Cargo help feature is `help-none`.
Use `just help-none` in the app to omit help, or `just help-none android`.
Help now comes from a pinned pd-help release at runtime. No downstream Pages
build stages help. The named catalog loads first and packs load on selection;
see [external help distribution](help-distribution.md).
