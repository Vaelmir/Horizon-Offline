param(
    [string]$BaseZip,
    [string]$OutDir = (Join-Path $PSScriptRoot "..\dist"),
    [switch]$Compact
)
$ErrorActionPreference = 'Stop'

# A compact (online-ready) distribution ships a launcher that signs players in via Microsoft.
# The fork must use its own Microsoft Entra app: never reuse Horizon's client ID, never invent one.
# HORIZON_MSA_CLIENT_ID is configuration: the CI workflow reads it from vars.HORIZON_MSA_CLIENT_ID,
# and a local build must pass it through the environment. Without it, the launcher reports
# sign-in as not configured and cannot start the game.
if ($Compact) {
    if (-not $env:HORIZON_MSA_CLIENT_ID) {
        throw "Compact build requires HORIZON_MSA_CLIENT_ID: register your fork's own Microsoft Entra app (public client, device-code flow), set HORIZON_MSA_CLIENT_ID in the environment, then rebuild. Do not reuse Horizon's client ID and do not invent one."
    }
}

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

Write-Host "Building horizon-prepare (release)..."
cargo build --release -p horizon-prepare --manifest-path (Join-Path $root "Cargo.toml")
if ($LASTEXITCODE -ne 0) { $ErrorActionPreference = 'Stop'; throw "horizon-prepare build failed" }
$ErrorActionPreference = 'Stop'

$client = Join-Path $root "target\release\horizon-official.exe"
$launcher = Join-Path $root "launcher\target\release\horizon-launcher.exe"
$prepare = Join-Path $root "target\release\horizon-prepare.exe"
if (-not (Test-Path -LiteralPath $client)) { throw "Missing $client" }
if (-not (Test-Path -LiteralPath $launcher)) { throw "Missing $launcher" }
if (-not (Test-Path -LiteralPath $prepare)) { throw "Missing $prepare" }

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
$manifestSha1 = (Get-FileHash -Algorithm SHA1 -LiteralPath $linkedManifest).Hash.ToLowerInvariant()
if ($manifestSha1 -ne '1b9e8c024b5f63994b6fe842d1adec0ea25bc264') {
    throw "Strategy B MANDATORY: Bundled manifest SHA1 mismatch. Expected 1b9e8c024b5f63994b6fe842d1adec0ea25bc264, got $manifestSha1"
}

# Authoritative research-lock integrity pins (provenance: the validated corrected Minecraft 26.3
# manifest and its bundled FreeType JAR, confirmed against QA evidence). These pins are required
# on both the existing-lock and fallback paths; a pin that cannot be established fails closed.
$expectedClientSha1 = 'e877b6a07acd633fb3bb475002175cec036e7b87'
$expectedServerSha1 = '33680f5f2ac32864d6d7cf5e56a705fdb3e05f4c'
$requiredLockFields = @('version', 'java_major', 'manifest_sha1', 'client_sha1', 'server_sha1')

function Test-LockPin([string]$Value, [string]$Name) {
    if ([string]::IsNullOrEmpty($Value)) {
        throw "Strategy B MANDATORY: research-lock.json integrity pin '$Name' cannot be established - failing closed"
    }
    if ($Value.Length -ne 40 -or $Value -notmatch '^[0-9a-fA-F]{40}$') {
        throw "Strategy B MANDATORY: research-lock.json pin '$Name' is not a 40-hex SHA-1: $Value"
    }
}

function Invoke-LockValidation($lockCheck, [string]$manifestSha1) {
    if (-not $lockCheck.minecraft) {
        throw "Strategy B MANDATORY: research-lock.json missing 'minecraft' object"
    }
    foreach ($field in $requiredLockFields) {
        if (-not $lockCheck.minecraft.PSObject.Properties.Name -contains $field) {
            throw "Strategy B MANDATORY: research-lock.json missing required field '$field'"
        }
        if ([string]::IsNullOrEmpty($lockCheck.minecraft.$field)) {
            throw "Strategy B MANDATORY: research-lock.json required field '$field' is empty"
        }
    }
    if ($lockCheck.minecraft.version -ne '26.3') { throw "Strategy B MANDATORY: research-lock.json version mismatch: $($lockCheck.minecraft.version)" }
    if ($lockCheck.minecraft.java_major -ne 25) { throw "Strategy B MANDATORY: research-lock.json java_major mismatch: $($lockCheck.minecraft.java_major)" }
    if ($lockCheck.minecraft.manifest_sha1 -ne $manifestSha1) { throw "Strategy B MANDATORY: research-lock.json manifest_sha1 mismatch: $($lockCheck.minecraft.manifest_sha1)" }
    Test-LockPin -Value $lockCheck.minecraft.client_sha1 -Name 'client_sha1'
    Test-LockPin -Value $lockCheck.minecraft.server_sha1 -Name 'server_sha1'
    if ($lockCheck.minecraft.client_sha1 -ne $expectedClientSha1) {
        throw "Strategy B MANDATORY: research-lock.json client_sha1 mismatch: $($lockCheck.minecraft.client_sha1)"
    }
    if ($lockCheck.minecraft.server_sha1 -ne $expectedServerSha1) {
        throw "Strategy B MANDATORY: research-lock.json server_sha1 mismatch: $($lockCheck.minecraft.server_sha1)"
    }
}

# Update research-lock.json with the correct manifest_sha1
$lockPath = Join-Path $stage "versions\26.3\research-lock.json"
if (-not (Test-Path -LiteralPath $lockPath)) {
    Write-Host "Strategy B: research-lock.json not found, creating with correct manifest_sha1 and integrity pins"
    $lockDir = Split-Path -Parent $lockPath
    if (-not (Test-Path -LiteralPath $lockDir)) { New-Item -ItemType Directory -Path $lockDir -Force | Out-Null }

    $lock = @{
        minecraft = @{
            version = "26.3"
            java_major = 25
            manifest_sha1 = $manifestSha1
            client_sha1 = $expectedClientSha1
            server_sha1 = $expectedServerSha1
        }
    }
    $json = $lock | ConvertTo-Json -Depth 5
    [System.IO.File]::WriteAllText($lockPath, $json, [System.Text.UTF8Encoding]::new($false))

    $lockCheck = Get-Content -LiteralPath $lockPath | ConvertFrom-Json
    Invoke-LockValidation -lockCheck $lockCheck -manifestSha1 $manifestSha1
} else {
    $lock = Get-Content -LiteralPath $lockPath | ConvertFrom-Json
    if (-not $lock.minecraft) { throw "Strategy B MANDATORY: research-lock.json missing 'minecraft' object" }

    # Preserve existing unrelated fields, only update manifest_sha1
    $lock.minecraft.manifest_sha1 = $manifestSha1
    $json = $lock | ConvertTo-Json -Depth 5
    [System.IO.File]::WriteAllText($lockPath, $json, [System.Text.UTF8Encoding]::new($false))

    $lockCheck = Get-Content -LiteralPath $lockPath | ConvertFrom-Json
    Invoke-LockValidation -lockCheck $lockCheck -manifestSha1 $manifestSha1
}
Write-Host "Updated research-lock.json manifest_sha1 to $manifestSha1"

# Mark the bundled 26.3 version as installed so the launcher's version resolution (which
# requires the .installed completion marker) recognizes it for horizon-launcher prepare.
New-Item -ItemType File -Path (Join-Path $stage "versions\26.3\.installed") -Force | Out-Null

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
Copy-Item -LiteralPath $prepare -Destination (Join-Path $versionDir "horizon-prepare.exe") -Force
$prepareToolsSrc = Join-Path $root "tools"
$prepareToolsDst = Join-Path $versionDir "tools"
if (Test-Path -LiteralPath $prepareToolsSrc) {
    if (Test-Path -LiteralPath $prepareToolsDst) { Remove-Item -LiteralPath $prepareToolsDst -Recurse -Force }
    Copy-Item -LiteralPath $prepareToolsSrc -Destination $prepareToolsDst -Recurse -Force
    Write-Host "Copied prepare tools to $prepareToolsDst"
} else {
    Write-Warning "Prepare tools not found at $prepareToolsSrc"
}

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

$zipName = "horizon-windows-x64-release-offline-" + (Get-Date -Format "yyyyMMdd-HHmm")
if ($Compact) { $zipName += "-compact" }
$zip = Join-Path $OutDir ($zipName + ".zip")
if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
if ($Compact) {
    # Compact profile: include only files needed for download-and-prepare,
    # excluding the bulk Minecraft asset payload (minecraft/, linked-minecraft/,
    # server-jars/, benchmarks/, cache/, telemetry/, run-leases/).
    $compactStage = Join-Path $env:TEMP ("horizon-offline-compact-" + $PID)
    if (Test-Path -LiteralPath $compactStage) { Remove-Item -LiteralPath $compactStage -Recurse -Force }
    New-Item -ItemType Directory -Path $compactStage | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $compactStage "versions\26.3") -Force | Out-Null

    Copy-Item -LiteralPath $launcher -Destination (Join-Path $compactStage "horizon-launcher.exe") -Force
    Copy-Item -LiteralPath $client -Destination (Join-Path $compactStage "versions\26.3\horizon-client.exe") -Force
    Copy-Item -LiteralPath $prepare -Destination (Join-Path $compactStage "versions\26.3\horizon-prepare.exe") -Force
    Copy-Item -LiteralPath (Join-Path $stage "versions\26.3\.installed") -Destination (Join-Path $compactStage "versions\26.3\.installed") -Force
    Copy-Item -LiteralPath (Join-Path $stage "versions\26.3\research-lock.json") -Destination (Join-Path $compactStage "versions\26.3\research-lock.json") -Force
    Copy-Item -LiteralPath (Join-Path $stage "CHANGELOG-build.md") -Destination (Join-Path $compactStage "CHANGELOG-build.md") -Force

    $toolsSrc = Join-Path $stage "versions\26.3\tools"
    if (Test-Path -LiteralPath $toolsSrc) {
        Copy-Item -LiteralPath $toolsSrc -Destination (Join-Path $compactStage "versions\26.3\tools") -Recurse -Force
    }
    $modsSrc = Join-Path $stage "versions\26.3\mods"
    if (Test-Path -LiteralPath $modsSrc) {
        Copy-Item -LiteralPath $modsSrc -Destination (Join-Path $compactStage "versions\26.3\mods") -Recurse -Force
    }
    foreach ($cfg in @("settings.json", "servers.dat", "horizon_official_server.txt", "PROVENANCE.json")) {
        $cfgPath = Join-Path $stage $cfg
        if (Test-Path -LiteralPath $cfgPath) {
            Copy-Item -LiteralPath $cfgPath -Destination (Join-Path $compactStage $cfg) -Force
        }
    }

    # Ship a portable marker beside the launcher so the extracted package stays self-contained:
    # all launcher-managed persistent data lives inside the extracted directory, not AppData.
    New-Item -ItemType File -Path (Join-Path $compactStage "portable.marker") -Force | Out-Null

    Compress-Archive -Path (Join-Path $compactStage "*") -DestinationPath $zip -CompressionLevel Optimal
    Remove-Item -LiteralPath $compactStage -Recurse -Force
} else {
    Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip -CompressionLevel Optimal
}
$zipHash = (Get-FileHash -Algorithm SHA256 $zip).Hash
$zipSize = (Get-Item -LiteralPath $zip).Length
Remove-Item -LiteralPath $stage -Recurse -Force

Write-Host ""
Write-Host "Built:  $zip"
Write-Host "Size:   $zipSize bytes"
Write-Host "SHA256: $zipHash"
Write-Host "Launcher: $launcherHash"
Write-Host "Client:   $clientHash"