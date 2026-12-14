# Compatibility entry point; the portable implementation also powers just web.
param([switch]$Debug, [switch]$SkipEngine, [switch]$HelpNone)
$ErrorActionPreference = 'Stop'
$buildArgs = @((Join-Path $PSScriptRoot 'build.py'), 'web')
if ($Debug) { $buildArgs += '--debug' }
if ($SkipEngine) { $buildArgs += '--skip-engine' }
if ($HelpNone) { $buildArgs += '--help-none' }
& python @buildArgs
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
