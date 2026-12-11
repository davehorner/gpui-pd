param([switch]$Debug,[string]$PublicUrl='/')
$ErrorActionPreference='Stop'
$integrationRoot=Split-Path -Parent $PSScriptRoot
Push-Location $integrationRoot
try {
    $env:CARGO_TARGET_DIR=Join-Path $integrationRoot 'target'
    $env:NO_COLOR='true'
    & python scripts/package-emidi-pd.py
    if($LASTEXITCODE){throw 'Pd sample packaging failed'}
    & python vendor/1-visible-dave/scripts/stage-pd-editor.py
    if($LASTEXITCODE){throw 'Pd editor asset staging failed'}
    Push-Location vendor/1-visible-dave
    try {
        $buildArgs=@('build','--locked','--public-url',$PublicUrl)
        if(!$Debug){$buildArgs+='--release'}
        & trunk @buildArgs
        if($LASTEXITCODE){throw 'Visible Dave Pd build failed'}
    } finally {Pop-Location}
} finally {Pop-Location}
