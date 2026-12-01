param(
    [string]$BaseZip,
    [string]$OutDir
)
$ErrorActionPreference = 'Stop'

$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if (-not $OutDir) { $OutDir = Join-Path $root "dist" }
New-Item -ItemType Directory -Path $OutDir -Force | Out-Null

if (-not $BaseZip) {
    $BaseZip = (Get-ChildItem -LiteralPath $OutDir -Filter "horizon-windows-x64-release-offline-*.zip" |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1).FullName
}
if (-not $BaseZip -or -not (Test-Path -LiteralPath $BaseZip)) {
    throw "No template ZIP found. Pass -BaseZip <path>"
}
$BaseZip = (Resolve-Path $BaseZip).Path

Write-Host "Building horizon-client (release)..."
$ErrorActionPreference = 'Continue'
cargo build --release -p horizon-official --manifest-path (Join-Path $root "Cargo.toml")
if ($LASTEXITCODE -ne 0) { $ErrorActionPreference = 'Stop'; throw "horizon-client build failed" }

Write-Host "Building horizon-launcher (release)..."
cargo build --release --manifest-path (Join-Path $root "launcher\Cargo.toml")
if ($LASTEXITCODE -ne 0) { $ErrorActionPreference = 'Stop'; throw "horizon-launcher build failed" }
$ErrorActionPreference = 'Stop'

$client = Join-Path $root "target\release\horizon-official.exe"
$launcher = Join-Path $root "launcher\target\release\horizon-launcher.exe"
if (-not (Test-Path -LiteralPath $client)) { throw "Missing $client" }
if (-not (Test-Path -LiteralPath $launcher)) { throw "Missing $launcher" }

$stage = Join-Path $env:TEMP ("horizon-offline-build-" + $PID)
if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory -Path $stage | Out-Null
Expand-Archive -LiteralPath $BaseZip -DestinationPath $stage -Force

$baseLauncher = Join-Path $stage "horizon-launcher.exe"
if (-not (Test-Path -LiteralPath (Join-Path $stage "horizon-launcher-legacy.exe"))) {
    Copy-Item -LiteralPath $baseLauncher -Destination (Join-Path $stage "horizon-launcher-legacy.exe")
}
Copy-Item -LiteralPath $launcher -Destination $baseLauncher -Force
$versionDir = Join-Path $stage "versions\26.3"
if (-not (Test-Path -LiteralPath $versionDir)) { throw "Template has no versions\26.3 folder" }
Copy-Item -LiteralPath $client -Destination (Join-Path $versionDir "horizon-client.exe") -Force

# Include the parity source tree so the launcher can verify preparers between versions
# (legacy_fingerprint/same_preparer read mods/horizon/src/test/java/.../parity).
$modsSrc = Join-Path $root "mods"
if (Test-Path -LiteralPath $modsSrc) {
    $modsDst = Join-Path $versionDir "mods"
    if (Test-Path -LiteralPath $modsDst) { Remove-Item -LiteralPath $modsDst -Recurse -Force }
    Copy-Item -LiteralPath $modsSrc -Destination $modsDst -Recurse -Force
}

$stamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
$launcherHash = (Get-FileHash -Algorithm SHA256 $baseLauncher).Hash
$clientHash = (Get-FileHash -Algorithm SHA256 (Join-Path $versionDir "horizon-client.exe")).Hash

$zip = Join-Path $OutDir ("horizon-windows-x64-release-offline-" + (Get-Date -Format "yyyyMMdd-HHmm") + ".zip")
if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip -CompressionLevel Optimal
$zipHash = (Get-FileHash -Algorithm SHA256 $zip).Hash
$zipSize = (Get-Item -LiteralPath $zip).Length
Remove-Item -LiteralPath $stage -Recurse -Force

Write-Host ""
Write-Host "Built:  $zip"
Write-Host "Size:   $zipSize bytes"
Write-Host "SHA256: $zipHash"
Write-Host "Launcher: $launcherHash"
Write-Host "Client:   $clientHash"
