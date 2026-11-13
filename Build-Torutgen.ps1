param([string]$OutputDirectory = '')
$ErrorActionPreference = 'Stop'
$cargoCommand = Get-Command cargo -ErrorAction SilentlyContinue
$cargoPath = if ($cargoCommand) { $cargoCommand.Source } else { Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }
if (-not (Test-Path -LiteralPath $cargoPath)) { throw 'Rust bulunamadı. rustup ile rust-toolchain.toml sürümünü kurun.' }
Push-Location $PSScriptRoot
try {
    & $cargoPath build --release --locked --workspace
    if ($LASTEXITCODE -ne 0) { throw 'Rust build başarısız.' }
    if (-not $OutputDirectory) { $currentVersion = (Get-Content -LiteralPath (Join-Path $PSScriptRoot 'VERSION') -Raw).Trim(); $OutputDirectory = Join-Path $PSScriptRoot "..\dist\torutgen-$currentVersion-build" }
    New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'target\release\torutgen-studio.exe') -Destination (Join-Path $OutputDirectory 'torutgen.exe') -Force
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'target\release\torutgen-player.exe') -Destination (Join-Path $OutputDirectory 'torutgen-player.exe') -Force
    Write-Output 'Build only. Verified release: python quality/release.py'
    Write-Output (Join-Path $OutputDirectory 'torutgen.exe')
} finally { Pop-Location }
