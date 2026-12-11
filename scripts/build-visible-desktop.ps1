param([switch]$Release)
$ErrorActionPreference='Stop'
$integrationRoot=Split-Path -Parent $PSScriptRoot
Push-Location $integrationRoot
try {
    $env:CARGO_TARGET_DIR=Join-Path $integrationRoot 'target'
    $buildArgs=@('build','--locked','--manifest-path','vendor/1-visible-dave/Cargo.toml','-p','brain-viewer','--bin','visible-dave','--features','pd,pd-editor,scripting')
    if($Release){$buildArgs+='--release'}
    & cargo @buildArgs
    if($LASTEXITCODE){throw 'Visible Dave desktop build failed'}
} finally {Pop-Location}
