param(
    [switch]$DebugBuild
)

$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
Push-Location $projectRoot
try {
    $buildProfile = if ($DebugBuild) { 'debug' } else { 'release' }
    $cargoArgs = @('build')
    if (-not $DebugBuild) { $cargoArgs += '--release' }

    Write-Host "[build] cargo $($cargoArgs -join ' ')" -ForegroundColor Cyan
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $source = Join-Path $projectRoot "target\$buildProfile\code-zero-companion.exe"
    if (-not (Test-Path $source)) {
        throw "Build artifact not found: $source"
    }
    $target = Join-Path $projectRoot 'CodeZeroCompanion.exe'
    try {
        Copy-Item $source $target -Force
    } catch {
        throw "Cannot write $target. Close CodeZeroCompanion.exe and try again."
    }
    $hash = (Get-FileHash $target -Algorithm SHA256).Hash
    Write-Host "[build] copied to: $target" -ForegroundColor Green
    Write-Host "[build] SHA-256: $hash" -ForegroundColor DarkGray
} finally {
    Pop-Location
}
