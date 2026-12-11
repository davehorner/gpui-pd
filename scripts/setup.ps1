$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $pin = (Get-Content -LiteralPath engine/pure-data-revision.txt -Raw).Trim()
    if (!(Test-Path -LiteralPath upstream/pure-data/.git)) {
        git clone --filter=blob:none https://github.com/pure-data/pure-data.git upstream/pure-data
        if ($LASTEXITCODE -ne 0) { throw 'Pd clone failed' }
        git -C upstream/pure-data checkout --detach $pin
        if ($LASTEXITCODE -ne 0) { throw 'Cannot check out pinned Pd revision' }
    }
    if (!(Test-Path -LiteralPath .tools/emsdk/.git)) {
        git clone --depth 1 https://github.com/emscripten-core/emsdk.git .tools/emsdk
        if ($LASTEXITCODE -ne 0) { throw 'Emscripten SDK clone failed' }
    }
    python .tools/emsdk/emsdk.py install 7.0.4
    if ($LASTEXITCODE -ne 0) { throw 'SDK installation failed' }
    python .tools/emsdk/emsdk.py activate 7.0.4 --embedded
    if ($LASTEXITCODE -ne 0) { throw 'SDK activation failed' }
    rustup target add wasm32-unknown-unknown
    if ($LASTEXITCODE -ne 0) { throw 'Rust WASM target installation failed' }
    cargo install wasm-bindgen-cli --version 0.2.127 --locked --root .tools
    if ($LASTEXITCODE -ne 0) { throw 'wasm-bindgen installation failed' }
} finally { Pop-Location }
