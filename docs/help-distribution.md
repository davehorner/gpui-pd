# External help distribution

The data owner is https://github.com/davehorner/pd-help. Version v0.1.1 contains
146 Vanilla, 643 ELSE and 193 Cyclone help patches and their original companions.
The manifest/catalog includes stable assigned IDs, object names, library and
path. IDs are not array positions and survive catalog sorting.

Default gpui-pd builds enable all help, downloaded at runtime. The sole Cargo
opt-out is `help-none`; browser builds use `-HelpNone` or `enabled: false`.
Per-library build selectors have been removed.
Core upstream examples are independent of reference help. Native help downloads are on by default; DSP ext-* features are separate. Browser Pages ships
only its help profile, pinned release information and loader. It must never stage
help ZIPs, patch files, companion audio or the full external metadata corpus.

The lightweight catalog loads before patch packs. A help selection downloads
only its library's ZIP, verifies the pinned byte count and SHA-256, rejects
unsafe archive paths/oversized contents, validates per-file hashes, then mounts
bytes into Pd's normal virtual filesystem. Browser cache keys are content hashes
in IndexedDB; native caches use GPUI_PD_HELP_CACHE or the platform cache directory.
GPUI_PD_HELP_OFFLINE forbids native network fetches and requires cached files.

Developer tooling uses Python's standard library:

```text
python scripts/fetch-help.py --profile default --destination target/pd-help
python scripts/fetch-help.py --profile default --destination target/pd-help --offline
```

Point GPUI_PD_HELP_CACHE at that directory to reuse the downloaded catalog and
pack blobs in native tests. Developer fetching defaults to all help; `--profile help-none` fetches nothing.
The combined developer manifest retains every file ID/name and relative path.
This extraction is developer-owned cache data, not an application packaging step.

Browser embedding:

```javascript
const help = await createHelpLibrary({release: pinnedRelease,
  onMetadata: metadata => wasm.editor_command('help-metadata', JSON.stringify(metadata))});
wasm.configure_library(JSON.stringify([...appExamples, ...help.examples]), JSON.stringify(help.metadata));
attachEditor(wasm, {help});
wasm.run();
```

Browser URLs use pd-help's versioned Pages mirror because GitHub release asset
URLs do not provide the required browser CORS contract. Native/developer clients
use release assets. catalog.json is served with transparent gzip and Vary:
Accept-Encoding; hash verification always uses decoded JSON. No separate .gz
URL is needed. A matching cached pack/catalog works offline after first fetch.

Use the direct `dave.thehorners.com/pd-help/` mirror URL in browser pins. The
`davehorner.github.io` redirect itself lacks the CORS header required by Android
WebView; checking only the final response with a command-line client misses it.

## Testing a released ZIP set

Download the pinned release into the developer cache, then run:

```text
node scripts/test-help-library.mjs
python scripts/audit-all-help.py --help-directory target/pd-help --seconds 1
node scripts/test-help-webview.mjs <CDP-port> --audio
```

The WebView test runs the production loader inside an existing debug browser
page, downloads the live catalog and all three ZIPs, verifies every companion,
and checks offline memory-cache reuse. With `--audio`, a supervised Worker
loads each original patch into the current Vanilla WASM engine and records one
second of stereo PCM statistics and console lines. Reports are under
`target/released-help-tests`. Unsupported extension objects, traps and timeouts
are failures. These tests do not establish acoustic playback or exercise GUI
controls, and the memory-cache check does not establish persistent IndexedDB
behavior across application restarts. The audit does not modify upstream help.

The pd-help pack builder preserves original file hashes and checks licenses;
gpui-pd's source audit validates its permissive native allowlists and pinned help
release records. GPL/LGPL/AGPL implementation code and the tutorial corpus are
not distributed. See pd-help provenance/retained notices for documentation
licenses; referring to an object in a help document does not include its C code.
