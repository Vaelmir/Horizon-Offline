param(
  [Parameter(Mandatory=$true)][string]$RunDir,
  [Parameter(Mandatory=$true)][string]$Tag,
  [Parameter(Mandatory=$true)][string]$OutDir,
  [string]$JavaHome
)
$ErrorActionPreference = 'Stop'
if ($JavaHome) { $env:JAVA_HOME = $JavaHome }
$env:HORIZON_LAUNCHER_HOME = $RunDir
$env:HORIZON_LAUNCHER_NO_SELF_UPDATE = '1'

# Fail closed: output directory must already exist; never auto-create (avoid silent wrong-target writes).
if (-not (Test-Path -LiteralPath $OutDir)) {
  throw "run-prepare: output directory not found: $OutDir"
}

$name = Split-Path $RunDir -Leaf
$out = Join-Path $OutDir ($name + '.' + $Tag + '.stdout.log')
$err = Join-Path $OutDir ($name + '.' + $Tag + '.stderr.log')
$exitFile = Join-Path $OutDir ($name + '.' + $Tag + '.exit.txt')

# Reserve the exit record exclusively BEFORE launching the child. FileMode.CreateNew fails if a
# record already exists (no stale record accepted); FileShare.None holds an exclusive handle for
# the lifetime of this run (child execution + record writing).
$exitStream = $null
try {
  $exitStream = New-Object System.IO.FileStream($exitFile, [System.IO.FileMode]::CreateNew, [System.IO.FileAccess]::Write, [System.IO.FileShare]::None)
} catch {
  throw "run-prepare: cannot reserve exit record (stale or concurrent record): $exitFile : $_"
}

$recordWritten = $false
try {
  $start = [System.DateTimeOffset]::UtcNow
  $psi = New-Object System.Diagnostics.ProcessStartInfo
  $psi.FileName = "$RunDir\horizon-launcher.exe"
  $psi.Arguments = 'prepare --minecraft ' + "$RunDir\minecraft" + ' --version ' + $Tag
  $psi.WorkingDirectory = $RunDir
  $psi.UseShellExecute = $false
  $psi.RedirectStandardOutput = $true
  $psi.RedirectStandardError = $true

  $proc = $null
  try {
    $proc = [System.Diagnostics.Process]::Start($psi)
  } catch {
    throw "run-prepare: failed to launch child: $_"
  }
  if ($null -eq $proc) {
    throw "run-prepare: Process.Start returned null"
  }

  $so = $proc.StandardOutput.ReadToEndAsync()
  $se = $proc.StandardError.ReadToEndAsync()
  $proc.WaitForExit()
  $end = [System.DateTimeOffset]::UtcNow
  $exitCode = $proc.ExitCode   # immediate capture after confirmed completion

  # Capture child streams before writing the record.
  try { $stdoutText = $so.Result } catch { $stdoutText = "STDOUT CAPTURE FAILED: $($_.Exception.Message)" }
  try { $stderrText = $se.Result } catch { $stderrText = "STDERR CAPTURE FAILED: $($_.Exception.Message)" }

  # Write the six-field record through the exclusively-held handle, then flush.
  $writer = New-Object System.IO.StreamWriter($exitStream)
  try {
    $record = @(
      ('RUN=' + $name),
      ('EXITCODE=' + $exitCode),
      ('START=' + $start.ToString('o')),
      ('END=' + $end.ToString('o')),
      ('CMD=' + $psi.FileName + ' ' + $psi.Arguments),
      ('CWD=' + $psi.WorkingDirectory)
    ) -join [Environment]::NewLine
    $writer.Write($record)
    $writer.Flush()
    $recordWritten = $true
  } finally {
    $writer.Close()
  }

  # Persist diagnostic streams (diagnostic only: a failure here must not erase the committed record).
  try { [System.IO.File]::WriteAllText($out, $stdoutText) } catch {}
  try { [System.IO.File]::WriteAllText($err, $stderrText) } catch {}

  # Echo the record to the verifier's captured wrapper stdout.
  Write-Output $record

  # Propagate the child's own result: nonzero child exit => nonzero wrapper exit, preserving the
  # wrapper-versus-child exit-code distinction.
  if ($exitCode -ne 0) {
    exit $exitCode
  }
}
catch {
  # Failure before/during record commit: release the handle and remove any reserved incomplete
  # record so it is never mistaken for a successful run. Then force nonzero exit.
  try {
    if ($null -ne $exitStream) {
      $exitStream.Close()
      $exitStream.Dispose()
      $exitStream = $null
    }
  } catch {}
  if (-not $recordWritten -and (Test-Path -LiteralPath $exitFile)) {
    try { Remove-Item -LiteralPath $exitFile -Force } catch {}
  }
  throw $_
}
finally {
  if ($null -ne $exitStream) {
    try { $exitStream.Flush() } catch {}
    try { $exitStream.Close() } catch {}
    try { $exitStream.Dispose() } catch {}
  }
}
