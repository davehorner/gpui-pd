# Build commands

The root justfile follows the Python-driven conventions in gpui-pd-chord-bank. Python 3.11+ and just are the entry points; npm is not needed. Use `just --set python python3 doctor` if your interpreter is named python3. Recipes run from the repository root.

| Command | Result |
| --- | --- |
| `just doctor` | Tool locations and platform/features |
| `just setup` | Pinned Emscripten 7.0.4, wasm-bindgen 0.2.127, Rust WASM target |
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
