# Same Python-driven recipe conventions as gpui-pd-chord-bank.
# Override an interpreter or native features with just --set python python3 ...
python := if os_family() == "windows" { "python" } else { "python3" }
features := "shell-bindings,ext-else,ext-cyclone,mcp"
shell_app := "scripts/help-browser"
set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

default:
    @just --list

# Show build tools, platform and selected native features.
doctor:
    {{python}} scripts/build.py doctor --features "{{features}}"

# Install the pinned Emscripten/wasm-bindgen tools and Rust WASM target.
setup:
    {{python}} scripts/build.py setup

# Run a JavaScript app through the current local Pd shell; Cargo sees untracked modules too.
run app=shell_app:
    {{python}} scripts/build.py run --app "{{app}}" --features "{{features}}"

# Shell hot reload for JavaScript development.
dev app=shell_app:
    {{python}} scripts/build.py dev --app "{{app}}" --features "{{features}}"

# Run the standalone Rust editor instead of a JavaScript shell app.
editor:
    {{python}} scripts/build.py editor --features "{{features}}"

check:
    {{python}} scripts/build.py check --features "{{features}}"

# Build the optimized custom shell host.
host:
    {{python}} scripts/build.py host --features "{{features}}"

# Build the native editor and shell executables for this OS.
native:
    {{python}} scripts/build.py native --features "{{features}}"

windows:
    {{python}} scripts/build.py windows --features "{{features}}"

macos:
    {{python}} scripts/build.py macos --features "{{features}}"

linux:
    {{python}} scripts/build.py linux --features "{{features}}"

# Optimized UI, reviewed ELSE/Cyclone engine, and complete static site in dist/.
web:
    {{python}} scripts/build.py web

wasm: web

# Rebuild optimized UI while reusing the shared engine.
web-ui:
    {{python}} scripts/build.py web-ui

# Faster UI build without wasm-opt; reuses the engine.
web-debug:
    {{python}} scripts/build.py web-debug --skip-engine

engine:
    {{python}} scripts/build.py engine

# Safari/iPhone browser output uses the same static site.
iphone-web: web

# Mobile IDs, patches, signing and platform wrappers belong to the consumer app.
# Refreshes that app's runtime from this checkout before packaging it.
android app:
    {{python}} scripts/build.py android --app "{{app}}"

android-release app:
    {{python}} scripts/build.py android-release --app "{{app}}"

android-install app:
    {{python}} scripts/build.py android-install --app "{{app}}"

# Native iOS packaging requires a Mac with Xcode and a consumer app checkout.
ios-simulator app:
    {{python}} scripts/build.py ios-simulator --app "{{app}}"

ios-device app:
    {{python}} scripts/build.py ios-device --app "{{app}}"

# Native runtime + editor tests. Uses help-none to keep tests independent of downloads.
test:
    {{python}} scripts/build.py test --features "{{features}}"

test-native:
    {{python}} scripts/build.py test-native

# Browser-host contracts plus a real WASM engine playback smoke test.
test-web:
    {{python}} scripts/build.py test-web

# Standalone licensing and static-site checks.
audit:
    {{python}} scripts/build.py audit

verify-web:
    {{python}} scripts/build.py verify-web

# Inspect crate release metadata/package contents; does not publish.
release-check:
    {{python}} scripts/build.py release-check

# Build and validate the existing GitHub Pages artifact.
pages:
    {{python}} scripts/build.py pages

# Random local port by default; opt into LAN hosting with bind=0.0.0.0.
serve port="0" bind="127.0.0.1":
    {{python}} scripts/build.py serve --port {{port}} --bind "{{bind}}"

# Metadata for the shell started by just run/dev (or GPUI_PD_MCP_INFO_FILE).
mcp-info:
    {{python}} scripts/build.py mcp-info

sizes:
    {{python}} scripts/build.py sizes

# No runtime help downloads. Example: just help-none native
help-none target="web-ui":
    {{python}} scripts/build.py {{target}} --help-none --features "{{features}}"

all:
    {{python}} scripts/build.py all --features "{{features}}"
