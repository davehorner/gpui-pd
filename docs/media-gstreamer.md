# Optional GStreamer media backend

Enable `media-gstreamer` to load `else/player~` files through GStreamer:

This feature currently decodes audio only (`audio/x-raw` into Pd). It does not
display video frames, provide a video surface, or implement video-player Pd
objects. Video playback would require a renderer and audio/video clock handling.

```powershell
cargo run --features media-gstreamer,ext-cyclone --bin gpui-pd
```

The root feature enables the native host and ELSE. On `pd-runtime`, it enables
the native engine, ELSE, and the optional GStreamer Rust dependency. It is off
by default. A native GStreamer development SDK and runtime plugins are required;
the feature does not install or bundle them. Browser WASM builds reject this
feature explicitly. The template Android/iPhone wrappers use the WASM engine and require media-none.

For an installed Windows MSVC SDK:

```powershell
$gstRoot = $env:GSTREAMER_1_0_ROOT_MSVC_X86_64
$env:PKG_CONFIG_PATH = Join-Path $gstRoot 'lib/pkgconfig'
$env:PATH = (Join-Path $gstRoot 'bin') + ';' + $env:PATH
cargo run --features media-gstreamer,ext-cyclone --bin gpui-pd
```

GStreamer decodes local files into interleaved float PCM. A small MIT adapter
implements the `soundfiler read` interface needed by the pinned original ELSE
`player~` abstraction. Pd arrays and the upstream `tabplayer~` handle playback,
sample-rate correction, speed/reverse, ranges, looping, fades and transport.
Audio continues through the host's existing Pd output, meters, volume and mute;
GStreamer does not open an audio device or run a second playback clock.

The build generates a copy of the original abstraction with its two
`soundfiler` objects replaced by `gpui/gst-soundfiler`. The vendored source and
all help/companion files remain unchanged. No FFmpeg code or dependency is added.
The adapter emits decoded PCM metadata (rate, channels and float format), not
the source file's original encoded bit depth.

Loads are synchronous and bounded to 15 seconds and 128 MiB of decoded PCM.
Files have at most 64 channels. Supported codecs depend on installed plugins;
decodebin skips factories advertised as GPL/AGPL. Applications remain responsible
for the GStreamer runtime/plugin distribution they package. No unrestricted
network URI loader is exposed. Filename-less `openpanel`, separate buffer
windows need their own host support.

The native host searches the unchanged bundled `Extra-files/audio` directory.
With this feature enabled, Pd's soundfile reader falls back to GStreamer when
native header detection reports an unknown format. This allows unchanged
`readsf~` patches to open MP3 and FLAC companions. The decoder writes bounded
PCM to a private temporary descriptor; Pd retains its existing FIFO, channel,
start/stop, onset-frame and completion behavior. Native formats and explicitly
requested raw formats continue through Pd's own reader. The fallback also
applies to unknown-format `soundfiler` reads. No source assets are converted or
modified on disk. The bundled `bubul.mp3`, `violin.flac` and a generated WAV
are covered by a readsf audio/stop regression.

Tests generate a stereo WAV and verify decoded channel values, pause/resume,
stop, loop/completion, speed/range, reverse, fades and missing-file diagnostics:

```powershell
cargo test -p pd-runtime --features media-gstreamer,ext-cyclone --test gstreamer_player
cargo tree -p pd-runtime --no-default-features -e normal
```

The default dependency tree contains no GStreamer crates. The optional build
also includes the pinned `gran.player~`, `pvoc.player~`, and `player.mc~`
abstractions, with generated adapters for the shared decoder and version-specific
helper interfaces. Their playback regression is separate from clean help loading.
Current regression status: `pvoc.player~` produces finite audio; `gran.player~`
has a nearly stationary sample scan, and `player.mc~` has a companion-path
initialization problem. Those two players are not yet playback-ready.

`else/sfload` loads local files into companion arrays through GStreamer and
reports decoded PCM metadata. Loading is synchronous; threaded loading and network
downloads are unsupported. `else/sfinfo` reports local decoded-file information.

`else/range.hsl` uses two stacked vanilla Pd sliders for the lower and upper
endpoints. List/set updates, endpoint dragging, and send/receive are supported;
the original single-track renderer and complete property/color interface are not.

API references: [GStreamer appsink](https://gstreamer.freedesktop.org/documentation/app/appsink.html)
and [Rust bindings](https://gstreamer.freedesktop.org/documentation/rust/stable/latest/docs/gstreamer/).

## Template distribution modes

The Pd shell app template separates decoder compilation from runtime distribution:

```text
just package windows help-none media-none mcp-off
just package windows default media-gstreamer-system mcp-off
just package windows default media-gstreamer-bundled mcp-off
```

`media-none` is the default: no GStreamer imports or runtime files, with normal
Pd synthesis/native soundfile support retained. `media-gstreamer-system` compiles
the decoder but expects an installed compatible runtime. Bundling is currently
Windows-only; other desktops support system/off. Web and mobile WebView/WebKit
packages reject GStreamer modes. Help selection is independent.

The Windows collector follows PE dependencies for ten audio plugins and retains
SDK license notices. It omits full-SDK video/plugin trees, development libraries,
headers and debug symbols. gstreamer-bundle.json records actual binaries, hashes,
versions, plugin licenses and remaining system dependencies. GPL/AGPL-reported
plugins are rejected; retain notices and review distribution obligations.

The curated GStreamer 1.26.1 bundle was tested playing MP3 and FLAC from an
extracted package with SDK paths/environment removed. This verifies independence
from the development SDK on the test Windows installation, not a pristine VM.
The bundle contains 30 runtime files (~11.42 MiB), plus SDK notices (~1.49 MiB).
No FFmpeg/x264/x265 binaries are in this tested bundle. See
[packaging profiles](packaging-profiles.md) for measured package comparisons.
