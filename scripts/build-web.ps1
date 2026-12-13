param([switch]$Debug, [switch]$SkipEngine, [switch]$HelpNone)
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    python scripts/package-library.py
    if ($LASTEXITCODE -ne 0) { throw 'Music library packaging failed' }
    if (!$SkipEngine) {
        python scripts/build-engine.py --extensions all
        if ($LASTEXITCODE -ne 0) { throw 'Upstream Pd engine build failed' }
    }
    $mode = 'release'
    $cargoArgs = @('rustc','--locked','--lib','--target','wasm32-unknown-unknown')
    if ($Debug) { $mode = 'debug' } else { $cargoArgs += '--release' }
    $cargoArgs += @('--','-C','link-arg=-zstack-size=8388608')
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { throw 'Rust WASM build failed' }
    $binder = Join-Path (Get-Location) '.tools/bin/wasm-bindgen.exe'
    if (!(Test-Path -LiteralPath $binder)) { $binder = 'wasm-bindgen' }
    & $binder "target/wasm32-unknown-unknown/$mode/gpui_pd.wasm" --target web --out-dir web/wasm
    if ($LASTEXITCODE -ne 0) { throw 'wasm-bindgen failed; install version 0.2.127' }
    if (!$Debug) {
        $optimizer = Join-Path (Get-Location) '.tools/emsdk/upstream/bin/wasm-opt.exe'
        if (!(Test-Path -LiteralPath $optimizer)) { throw 'Install the pinned Emscripten SDK (wasm-opt is required for release)' }
        # Enable only browser-supported features used by Rust/wasm-bindgen.
        # --all-features can emit compact imports unsupported by current browsers.
        & $optimizer web/wasm/gpui_pd_bg.wasm -Oz --enable-mutable-globals --enable-sign-ext --enable-bulk-memory --enable-reference-types --enable-multivalue --enable-nontrapping-float-to-int --enable-simd --strip-debug --strip-producers -o web/wasm/gpui_pd_bg.opt.wasm
        if ($LASTEXITCODE -ne 0) { throw 'WASM optimization failed' }
        Move-Item -LiteralPath web/wasm/gpui_pd_bg.opt.wasm -Destination web/wasm/gpui_pd_bg.wasm -Force
    }
    # Remove only this project's generated distribution, after checking its absolute path.
    $dist = Join-Path (Get-Location) 'dist'
    if (Test-Path -LiteralPath $dist) {
        if ((Resolve-Path -LiteralPath $dist).Path -ne $dist) { throw 'Unexpected distribution path' }
        Remove-Item -LiteralPath $dist -Recurse -Force
    }
    New-Item -ItemType Directory -Force dist/web,dist/licenses | Out-Null
    Copy-Item -LiteralPath index.html -Destination dist/index.html
    (Get-Item -LiteralPath dist/index.html).LastWriteTime = Get-Date
    Copy-Item -LiteralPath web/main.js,web/startup.js,web/download-status.js,web/editor-host.js,web/canvas-pan.js,web/help-library.js,web/mcp-bridge.js,web/help-audition.js,web/pd-worklet.js,web/music-library.js -Destination dist/web
    Copy-Item -LiteralPath crates/pd-runtime/web/live-engine.js -Destination dist/web/live-engine.js
    Copy-Item -LiteralPath web/wasm,web/engine -Destination dist/web -Recurse
    Copy-Item -LiteralPath public/licenses -Destination dist -Recurse -Force
    New-Item -ItemType Directory -Force dist/library | Out-Null
    Copy-Item -LiteralPath public/library/core-manifest.json -Destination dist/library/manifest.json
    Copy-Item -LiteralPath public/library/core-assets.bin -Destination dist/library/assets.bin
    $pin = Get-Content help-release.json -Raw | ConvertFrom-Json
    @{enabled=(!$HelpNone);release=$pin} | ConvertTo-Json -Depth 20 | Set-Content -Encoding utf8 dist/help-source.json
    # Help and companion files are downloaded lazily from pd-help at runtime.
    python scripts/package-assets.py
    if ($LASTEXITCODE -ne 0) { throw 'Static asset packaging failed' }
    Get-ChildItem dist/web/wasm/*.wasm,dist/web/engine/*.wasm | Select-Object Name,Length
} finally { Pop-Location }
