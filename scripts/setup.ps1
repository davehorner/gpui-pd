# Compatibility entry point; Windows/macOS/Linux use the same pinned setup.
$ErrorActionPreference = 'Stop'
& python (Join-Path $PSScriptRoot 'build.py') setup
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
