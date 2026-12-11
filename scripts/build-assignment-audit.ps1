param([string]$Bindgen)
$ErrorActionPreference='Stop'
$workspace=Split-Path -Parent $PSScriptRoot
Push-Location $workspace
try {
    $env:CARGO_TARGET_DIR=Join-Path $workspace 'target'
    cargo build --manifest-path scripts/assignment-audit/Cargo.toml --locked --target wasm32-unknown-unknown --release
    if($LASTEXITCODE){throw 'Assignment audit WASM build failed'}
    $lock=Get-Content scripts/assignment-audit/Cargo.lock -Raw
    $version=[regex]::Match($lock,'name = "wasm-bindgen"\r?\nversion = "([^"]+)"').Groups[1].Value
    if(!$Bindgen){
        $cached=Join-Path $env:LOCALAPPDATA "trunkrs/trunk/cache/wasm-bindgen-$version/wasm-bindgen.exe"
        $Bindgen=if(Test-Path -LiteralPath $cached){$cached}else{'wasm-bindgen'}
    }
    if((& $Bindgen --version) -ne "wasm-bindgen $version"){throw "Use -Bindgen with wasm-bindgen $version"}
    $destination=Join-Path $workspace 'target/assignment-audit'
    New-Item -ItemType Directory -Force (Join-Path $destination 'pkg') | Out-Null
    & $Bindgen --target web --out-dir (Join-Path $destination 'pkg') target/wasm32-unknown-unknown/release/pd_assignment_audit.wasm
    if($LASTEXITCODE){throw 'Assignment audit bindings failed'}
    Copy-Item -LiteralPath scripts/assignment-audit/index.html -Destination (Join-Path $destination 'index.html')
    $runtime=Join-Path $destination 'pd-runtime'
    New-Item -ItemType Directory -Force $runtime | Out-Null
    Get-ChildItem -LiteralPath crates/pd-runtime/web | Copy-Item -Destination $runtime -Recurse -Force
    Write-Output "Serve $destination on localhost and click Run all assignments."
} finally {Pop-Location}
