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

Write-Host "Building horizon-official (release)..."
$ErrorActionPreference = 'Continue'
cargo build --release -p horizon-official --manifest-path (Join-Path $root "Cargo.toml")
if ($LASTEXITCODE -ne 0) { $ErrorActionPreference = 'Stop'; throw "horizon-official build failed" }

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

# Strategy B: Replace linked manifest with bundled manifest for Minecraft 26.3
# The linked manifest declares lwjgl-freetype:3.4.3 but the packaged jar is at
# lwjgl-freetype:3.4.3-mojang-2.15.0. The bundled manifest has the correct coordinates.
$linkedManifest = Join-Path $stage "linked-minecraft\versions\26.3\26.3.json"
$bundledManifest = Join-Path $stage "minecraft\versions\26.3\26.3.json"
if (-not (Test-Path -LiteralPath $bundledManifest)) {
    throw "Strategy B MANDATORY: Bundled manifest not found at $bundledManifest - cannot produce corrected package"
}
Copy-Item -LiteralPath $bundledManifest -Destination $linkedManifest -Force
$manifestSha1 = (Get-FileHash -Algorithm SHA1 -LiteralPath $linkedManifest).Hash
if ($manifestSha1 -ne '1b9e8c024b5f63994b6fe842d1adec0ea25bc264') {
    throw "Strategy B MANDATORY: Bundled manifest SHA1 mismatch. Expected 1b9e8c024b5f63994b6fe842d1adec0ea25bc264, got $manifestSha1"
}

# Update research-lock.json with the correct manifest_sha1
$lockPath = Join-Path $stage "versions\26.3\research-lock.json"
if (-not (Test-Path -LiteralPath $lockPath)) {
    Write-Host "Strategy B: research-lock.json not found, creating with correct manifest_sha1"
    $lockDir = Split-Path -Parent $lockPath
    if (-not (Test-Path -LiteralPath $lockDir)) { New-Item -ItemType Directory -Path $lockDir -Force | Out-Null }
    
    # Validate the research-lock schema against authoritative project evidence
    # Provenance: these pins come from the validated QA staging tree (staging-26.3-strategy-b)
    # and the corrected Minecraft 26.3 manifest. They must match exactly.
    $lock = @{
        minecraft = @{
            version = "26.3"
            java_major = 25
            manifest_sha1 = $manifestSha1
            client_sha1 = "e877b6a07acd633fb3bb475002175cec036e7b87"
            server_sha1 = "33680f5f2ac32864d6d7cf5e56a705fdb3e05f4c"
        }
    }
    $lock | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $lockPath -Encoding UTF8
    
    # Re-read and validate the resulting JSON
    $lockCheck = Get-Content -LiteralPath $lockPath | ConvertFrom-Json
    if (-not $lockCheck.minecraft) { 
        throw "Strategy B MANDATORY: research-lock.json missing 'minecraft' object after creation" 
    }
    $requiredFields = @('version', 'java_major', 'manifest_sha1', 'client_sha1', 'server_sha1')
    foreach ($field in $requiredFields) {
        if (-not $lockCheck.minecraft.$field) {
            throw "Strategy B MANDATORY: research-lock.json missing required field '$field' after creation"
        }
    }
    if ($lockCheck.minecraft.version -ne '26.3') { throw "Strategy B MANDATORY: research-lock.json version mismatch" }
    if ($lockCheck.minecraft.java_major -ne 25) { throw "Strategy B MANDATORY: research-lock.json java_major mismatch" }
    if ($lockCheck.minecraft.manifest_sha1 -ne $manifestSha1) { throw "Strategy B MANDATORY: research-lock.json manifest_sha1 mismatch after creation" }
} else {
    $lock = Get-Content -LiteralPath $lockPath | ConvertFrom-Json
    if (-not $lock.minecraft) { throw "Strategy B MANDATORY: research-lock.json missing 'minecraft' object" }
    
    # Preserve existing unrelated fields, only update manifest_sha1
    $lock.minecraft.manifest_sha1 = $manifestSha1
    $lock | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $lockPath -Encoding UTF8
    
    # Re-read and validate
    $lockCheck = Get-Content -LiteralPath $lockPath | ConvertFrom-Json
    if ($lockCheck.minecraft.manifest_sha1 -ne $manifestSha1) {
        throw "Strategy B MANDATORY: research-lock.json manifest_sha1 verification failed after write"
    }
}
Write-Host "Updated research-lock.json manifest_sha1 to $manifestSha1"

# Verify the corrected linked manifest has the correct FreeType coordinate
$correctedManifest = Get-Content -LiteralPath $linkedManifest -Raw | ConvertFrom-Json
# Find the main artifact (no classifier) for lwjgl-freetype
$freetypeLib = $correctedManifest.libraries | Where-Object { $_.name -like 'org.lwjgl:lwjgl-freetype:*' -and $_.name -notlike '*:natives-*' }
if (-not $freetypeLib) {
    throw "Strategy B MANDATORY: Corrected manifest missing lwjgl-freetype library"
}
if ($freetypeLib.name -ne 'org.lwjgl:lwjgl-freetype:3.4.3-mojang-2.15.0') {
    throw "Strategy B MANDATORY: Corrected manifest has wrong FreeType coordinate: $($freetypeLib.name)"
}

# Verify the expected JAR exists with correct checksum and size
$jarPath = Join-Path $stage "minecraft\libraries\org\lwjgl\lwjgl-freetype\3.4.3-mojang-2.15.0\lwjgl-freetype-3.4.3-mojang-2.15.0.jar"
if (-not (Test-Path -LiteralPath $jarPath)) {
    throw "Strategy B MANDATORY: Expected JAR not found at $jarPath"
}
$jarSha1 = (Get-FileHash -Algorithm SHA1 -LiteralPath $jarPath).Hash
if ($jarSha1 -ne '134bc57b83e78a7f954a0f078093e319739d42ea') {
    throw "Strategy B MANDATORY: JAR SHA1 mismatch. Expected 134bc57b83e78a7f954a0f078093e319739d42ea, got $jarSha1"
}
$jarSize = (Get-Item -LiteralPath $jarPath).Length
if ($jarSize -ne 469281) {
    throw "Strategy B MANDATORY: JAR size mismatch. Expected 469281, got $jarSize"
}

Write-Host "Strategy B verification PASSED: manifest, lock, and JAR all validated (SHA1: $manifestSha1)"

$baseLauncher = Join-Path $stage "horizon-launcher.exe"
# Base template doesn't have horizon-launcher.exe at root, just install our new build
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
    Write-Host "Copied parity source tree to $modsDst"
} else {
    Write-Warning "Parity source tree not found at $modsSrc"
}

$stamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
$launcherHash = (Get-FileHash -Algorithm SHA256 $baseLauncher).Hash
$clientHash = (Get-FileHash -Algorithm SHA256 (Join-Path $versionDir "horizon-client.exe")).Hash
@"
# Horizon Offline build — $stamp

- Base template: $([IO.Path]::GetFileName($BaseZip))
- Base template SHA256: $((Get-FileHash -Algorithm SHA256 $BaseZip).Hash)
- Launcher: $launcherHash
- Client:   $clientHash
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