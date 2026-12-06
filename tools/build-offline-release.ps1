param(
    [string]$BaseZip,
    [string]$OutDir = (Join-Path $PSScriptRoot "..\dist")
)
$ErrorActionPreference = 'Stop'

$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
# The newest offline build is the template: it carries the native mods, assets and
# launcher the game folder is paired with. Pass -BaseZip to build from another one.
if (-not $BaseZip) {
    $BaseZip = (Get-ChildItem -LiteralPath $OutDir -Filter "horizon-windows-x64-release-offline-*.zip" |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1).FullName
}
if (-not $BaseZip) {
    throw "No offline ZIP to build from: pass -BaseZip <path>"
}
$BaseZip = (Resolve-Path $BaseZip).Path
if (-not (Test-Path -LiteralPath $BaseZip)) {
    throw "Template ZIP not found: $BaseZip"
}

Write-Host "Building horizon-client (release)..."
$ErrorActionPreference = 'Continue'
cargo build --release -p horizon-client --manifest-path (Join-Path $root "Cargo.toml")
if ($LASTEXITCODE -ne 0) { $ErrorActionPreference = 'Stop'; throw "horizon-client build failed" }

Write-Host "Building horizon-launcher (release)..."
cargo build --release --manifest-path (Join-Path $root "launcher\Cargo.toml")
if ($LASTEXITCODE -ne 0) { $ErrorActionPreference = 'Stop'; throw "horizon-launcher build failed" }
$ErrorActionPreference = 'Stop'

$client = Join-Path $root "target\release\horizon-client.exe"
$launcher = Join-Path $root "launcher\target\release\horizon-launcher.exe"
if (-not (Test-Path -LiteralPath $client)) { throw "Missing $client" }
if (-not (Test-Path -LiteralPath $launcher)) { throw "Missing $launcher" }

$stage = Join-Path $env:TEMP ("horizon-offline-build-" + $PID)
if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory -Path $stage | Out-Null
Expand-Archive -LiteralPath $BaseZip -DestinationPath $stage -Force

# Strategy B: Replace linked manifest with bundled manifest for Minecraft 26.3
# The linked manifest declares lwjgl-freetype:3.4.3 but the packaged jar is at
# lwjgl-freetype:3.4.3-mojang-2.15.0. The bundled manifest has the correct coordinates.
$linkedManifest = Join-Path $stage "linked-minecraft\versions\26.3\26.3.json"
$bundledManifest = Join-Path $stage "minecraft\versions\26.3\26.3.json"
if (Test-Path -LiteralPath $bundledManifest) {
    Copy-Item -LiteralPath $bundledManifest -Destination $linkedManifest -Force
    $manifestSha1 = (Get-FileHash -Algorithm SHA1 -LiteralPath $linkedManifest).Hash

    # Update research-lock.json with the correct manifest_sha1
    $lockPath = Join-Path $stage "versions\26.3\research-lock.json"
    if (Test-Path -LiteralPath $lockPath) {
        $lock = Get-Content -LiteralPath $lockPath | ConvertFrom-Json
        $lock.minecraft.manifest_sha1 = $manifestSha1
        $lock | ConvertTo-Json | Set-Content -LiteralPath $lockPath
        Write-Host "Updated research-lock.json manifest_sha1 to $manifestSha1"
    }

    Write-Host "Replaced linked manifest with bundled manifest (SHA1: $manifestSha1)"
} else {
    Write-Warning "Bundled manifest not found at $bundledManifest - skipping Strategy B replacement"
}

$baseLauncher = Join-Path $stage "horizon-launcher.exe"
if (-not (Test-Path -LiteralPath (Join-Path $stage "horizon-launcher-legacy.exe"))) {
    Copy-Item -LiteralPath $baseLauncher -Destination (Join-Path $stage "horizon-launcher-legacy.exe")
}
Copy-Item -LiteralPath $launcher -Destination $baseLauncher -Force
$versionDir = Join-Path $stage "versions\26.3"
if (-not (Test-Path -LiteralPath $versionDir)) { throw "Template has no versions\26.3 folder" }
Copy-Item -LiteralPath $client -Destination (Join-Path $versionDir "horizon-client.exe") -Force

$stamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
$launcherHash = (Get-FileHash -Algorithm SHA256 $baseLauncher).Hash
$clientHash = (Get-FileHash -Algorithm SHA256 (Join-Path $versionDir "horizon-client.exe")).Hash
@"
# Horizon Offline build — $stamp

- Base template: $([IO.Path]::GetFileName($BaseZip))
- Launcher: $launcherHash
- Client: $clientHash
- GUI and CLI offline identity use horizon-player.txt (Batch 2 behavior).
- Junction creation falls back to a synced copy on non-NTFS drives.
"@ | Set-Content -LiteralPath (Join-Path $stage "CHANGELOG-build.md") -Encoding ASCII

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
