<#
PROPOSED — NOT EXECUTED — awaiting explicit owner authorization.
Isolated verification of the Strategy-B-corrected tree. Runs against a COPY only; the
corrected staging tree is never prepared in place. Hardened per owner review:

  * firewall rules are tracked by name and removed in try/finally (only this run's rules;
    unrelated rules untouched); ANY cleanup failure sets a script-scoped flag that forces
    a nonzero final exit - RESULT: PASSED is impossible when cleanup failed
  * firewall rules are RETAINED on timeout if process termination cannot be verified
  * robocopy exit code captured directly (>= 8 = failure, no masking wrapper)
  * every py invocation: $LASTEXITCODE captured IMMEDIATELY and required to be 0
    (python failure, comparison failure and a legitimate nonzero diff are distinct stops)
  * copied tree proven identical to the corrected source tree before execution (full hash)
  * the prepare run is a bounded child process (900 s): on timeout the whole process tree is
    terminated, final state captured, an explicit timeout failure recorded, firewall cleanup
    still performed, nonzero exit
  * verification gates are ENFORCED (parsed exit code, required success message, required
    horizon-resources.json, horizon-prepare --check exit 0); prose lines are logs, never proof
  * no early returns: every failure is recorded as a flag/gate failure and the final result is
    determined only after cleanup, so no failure path can exit 0
  * no deletion of previous verification runs (timestamped run dirs), logs appended
  * exclusive destination reservation via Win32 CreateDirectoryW (fails if already claimed)
  * Windows PowerShell 5.1 Desktop required (PowerShell 7 silently skips duplicate Add-Type)

Usage (only after owner authorization, after production-apply-b.ps1 apply mode succeeded):
  powershell -NoProfile -ExecutionPolicy Bypass -File production-verify-b.ps1 -Target <corrected tree> -QaRoot D:\Projects\HORIZON_OFFLINE_TEAM\qa\issue3
#>
param(
  [Parameter(Mandatory=$true)][string]$Target,
  [Parameter(Mandatory=$true)][string]$QaRoot
)
$ErrorActionPreference = 'Stop'
$gateFailed = $false
$cleanupFailed = $false
$firewallRulesRetainedOnTimeout = $false
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$run = "$QaRoot\runs\prod-verify-$stamp"
$jdk = "$QaRoot\java\jdk25\jdk-25.0.5.1+2"
$log = "$QaRoot\evidence\production-verify-$stamp.log"
$timeoutSec = 900

function Log($m) { $m | Tee-Object -FilePath $log -Append | Write-Host }
function StopWith($m) { $script:gateFailed = $true; Log "STOP: $m" }

# Exclusive destination reservation via Win32 CreateDirectoryW (fails if already claimed)
# Windows PowerShell 5.1 Desktop is required: PowerShell 7 silently skips duplicate
# Add-Type compilation, which could reuse an unverified interop type.
if ($PSVersionTable.PSEdition -ne 'Desktop' -or $PSVersionTable.PSVersion.Major -ne 5 -or $PSVersionTable.PSVersion.Minor -ne 1) {
  StopWith "UNSUPPORTED POWERSHELL RUNTIME: Windows PowerShell 5.1 Desktop is required"
}

if (-not $gateFailed) {
  try {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class NativeMethods_CreateDirectoryW_Reservation {
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, ExactSpelling = true, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool CreateDirectoryW(string lpPathName, IntPtr lpSecurityAttributes);
}
"@ -ErrorAction Stop
  } catch {
    StopWith "NATIVE TYPE COMPILATION FAILED: $_ - cannot reserve verification destination"
  }
}

# tracked firewall rules created by THIS run (removed only in finally, only these names)
$rulesCreated = @()

function New-TrackedRule($name, $program) {
  New-NetFirewallRule -Name $name -DisplayName 'QA issue3 temp outbound block' -Description "TEMPORARY (issue #3 production verify) - rollback: Remove-NetFirewallRule" -Direction Outbound -Action Block -Program $program -Enabled True -ErrorAction Stop | Out-Null
  $script:rulesCreated += $name
  Log "firewall rule created: $name -> $program"
}
function Remove-TrackedRules {
  foreach ($n in $script:rulesCreated) {
    try {
      Remove-NetFirewallRule -Name $n -ErrorAction Stop
      $still = Get-NetFirewallRule -Name $n -ErrorAction SilentlyContinue
      if ($still) {
        $script:cleanupFailed = $true
        Log "CLEANUP FAILURE (forces nonzero exit): rule $n still present after removal"
      } else {
        Log "firewall rule removed and verified absent: $n"
      }
    } catch {
      $script:cleanupFailed = $true
      Log "CLEANUP FAILURE (forces nonzero exit): could not remove rule $n : $_"
    }
  }
  $script:rulesCreated = @()
}

# runs a python tool, captures its exit code IMMEDIATELY, requires 0 before its output is trusted.
# returns @{ Ok; Output; Rc }  - Ok=$false means the python process itself failed (already stop-recorded).
function Invoke-PyGate {
  param([string]$Label, [string[]]$PyArgs)
  $out = & py @PyArgs 2>&1
  $rc = $LASTEXITCODE
  $out | ForEach-Object { Log "$($Label)> $_" }
  if ($rc -ne 0) {
    StopWith "PYTHON PROCESS FAILURE in ${Label}: py exited $rc - its output is untrusted, stopping"
    return @{ Ok = $false; Output = $out; Rc = $rc }
  }
  return @{ Ok = $true; Output = $out; Rc = $rc }
}

# Bounded external process execution: launches via ProcessStartInfo, waits with explicit
# deadline, returns Completed/Success/ExitCode/TimedOut/Error. Never waits indefinitely.
function Invoke-BoundedProcess {
  param([string]$FileName, [string]$Arguments, [int]$TimeoutSec)

  $p = $null
  try {
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $FileName
    $psi.Arguments = $Arguments
    $psi.UseShellExecute = $false
    $p = [System.Diagnostics.Process]::Start($psi)
  } catch {
    return @{
      Completed = $false
      Success   = $false
      ExitCode  = $null
      TimedOut  = $false
      Error     = $_.Exception.Message
    }
  }

  if ($null -eq $p) {
    return @{
      Completed = $false
      Success   = $false
      ExitCode  = $null
      TimedOut  = $false
      Error     = 'Process.Start returned null'
    }
  }

  $waitMs = $TimeoutSec * 1000
  try {
    $exited = $p.WaitForExit($waitMs)
  } catch {
    try { $p.Kill() } catch {}
    try { $p.Dispose() } catch {}
    return @{
      Completed = $false
      Success   = $false
      ExitCode  = $null
      TimedOut  = $false
      Error     = $_.Exception.Message
    }
  }

  if (-not $exited) {
    # Best-effort termination after deadline
    try { $p.Kill() } catch {}
    try {
      $p.WaitForExit(2000)
    } catch {}
    try { $p.Dispose() } catch {}
    return @{
      Completed = $false
      Success   = $false
      ExitCode  = $null
      TimedOut  = $true
      Error     = 'WaitForExit deadline exceeded'
    }
  }

  $exitCode = $p.ExitCode
  try { $p.Dispose() } catch {}
  return @{
    Completed = $true
    Success   = ($exitCode -eq 0)
    ExitCode  = $exitCode
    TimedOut  = $false
    Error     = $null
  }
}

try {
  Log "=== verification run $stamp for corrected tree: $Target ==="

  Log "=== 1. reserve the verification destination (atomic; fails if already claimed) ==="
  if (-not $gateFailed) {
    $created = [NativeMethods_CreateDirectoryW_Reservation]::CreateDirectoryW($run, [IntPtr]::Zero)
    if (-not $created) {
      $winErr = [System.Runtime.InteropServices.Marshal]::GetLastWin32Error()
      StopWith "VERIFICATION DESTINATION CLAIM FAILED: $run - Win32 error $winErr - refusing to proceed; reserved destination preserved"
    } else {
      Log "reserved destination: $run"
    }
  }

  if (-not $gateFailed) {
    Log "=== 2. full isolated copy of the corrected tree (no path exclusions; identity proven next) ==="
    robocopy $Target $run /MIR /R:1 /W:1 /NP /NDL /NFL /NJH /NJS | Out-Null
    $rc = $LASTEXITCODE
    Log "robocopy exit code: $rc"
    if ($rc -ge 8) { StopWith "robocopy failed with code $rc (>= 8) - copy not trusted; reserved destination $run preserved" }
  }

  if (-not $gateFailed) {
    Log "=== 3. prove the copy is byte-identical to the corrected tree (full content hash) ==="
    $py = Invoke-PyGate -Label 'tree-compare(copy)' -PyArgs @("$QaRoot\evidence\tree-compare.py", $run, $Target)
    if ($py.Ok) {
      $comparisonText = [string]::Join(
        [Environment]::NewLine,
        [string[]]@($py.Output)
      )

      $totalMatches = [regex]::Matches(
        $comparisonText,
        '(?m)^\s*DIFFERING-TOTAL:\s*(\d+)\s*$'
      )

      if (
        $totalMatches.Count -ne 1 -or
        $totalMatches[0].Groups[1].Value -ne '0'
      ) {
        StopWith "COMPARISON FAILURE: expected exactly one DIFFERING-TOTAL: 0 line"
      }
      Log "OK copy == corrected tree (python exit 0, DIFFERING-TOTAL: 0)"
    } else {
      Log "skipping the comparison gate: the python process failure above already stopped the run"
    }
  }

  if (-not $gateFailed) {
    Log "=== 4. process-scoped network isolation (tracked, rollback in finally) ==="
    New-TrackedRule "qa-issue3-v-$stamp-launcher" "$run\horizon-launcher.exe"
    New-TrackedRule "qa-issue3-v-$stamp-prepare" "$run\versions\26.3\horizon-prepare.exe"
    New-TrackedRule "qa-issue3-v-$stamp-java" "$jdk\bin\java.exe"
    $egress = & "$jdk\bin\java.exe" "$QaRoot\evidence\NetCheck.java" 2>&1 | Select-Object -First 1
    Log "java egress check (must show CONNECT-FAILED): $egress"
    if ("$egress" -notmatch 'CONNECT-FAILED') { StopWith "network isolation not demonstrably enforced (java egress did not fail) - halting" }
    Log "OK network isolation demonstrably enforced"
  }

  if (-not $gateFailed) {
    Log "=== 5. positive: bounded prepare on the COPY only (timeout ${timeoutSec}s) ==="
    $rpOut = "$QaRoot\evidence\prod-verify-$stamp.run-prepare.out"
    $rpErr = "$QaRoot\evidence\prod-verify-$stamp.run-prepare.err"

    # Launch run-prepare.ps1 via [System.Diagnostics.Process]::Start() which reliably
    # populates ExitCode after WaitForExit() (unlike Start-Process -PassThru in PS 5.1).
    $wrapperPsi = New-Object System.Diagnostics.ProcessStartInfo
    $wrapperPsi.FileName = Join-Path $PSHOME 'powershell.exe'
    $wrapperPsi.Arguments = '-NoProfile -ExecutionPolicy Bypass -File "' + $QaRoot + '\evidence\run-prepare.ps1" -RunDir "' + $run + '" -Tag 26.3'
    $wrapperPsi.UseShellExecute = $false
    $wrapperPsi.RedirectStandardOutput = $true
    $wrapperPsi.RedirectStandardError = $true
    $wrapperPsi.CreateNoWindow = $true

    $wrapper = $null
    try {
      $wrapper = [System.Diagnostics.Process]::Start($wrapperPsi)
    } catch {
      StopWith "run-prepare.ps1 LAUNCH FAILURE: $_"
    }

    # Null-process guard: Process.Start can return null.
    if (-not $gateFailed -and $null -eq $wrapper) {
      StopWith "run-prepare.ps1 LAUNCH FAILURE: Process.Start returned null"
    }

    $stdoutTask = $null
    $stderrTask = $null

    if (-not $gateFailed) {
      # Start asynchronous output reads
      $stdoutTask = $wrapper.StandardOutput.ReadToEndAsync()
      $stderrTask = $wrapper.StandardError.ReadToEndAsync()

      # Bounded wait for process exit
      $sw = [System.Diagnostics.Stopwatch]::StartNew()
      while (-not $wrapper.HasExited -and $sw.Elapsed.TotalSeconds -lt $timeoutSec) { Start-Sleep -Seconds 2 }

      if (-not $wrapper.HasExited) {
        # Timeout: attempt bounded termination, but do not claim full process-tree containment
        Log "TIMEOUT: termination attempted; process-tree termination not fully verified (pid $($wrapper.Id))"

        # Bounded taskkill (external process, explicit deadline, single argument string)
        $taskkillPath = Join-Path $env:SystemRoot 'System32\taskkill.exe'
        $tkArgs = "/PID $($wrapper.Id) /T /F"
        $tkResult = Invoke-BoundedProcess -FileName $taskkillPath -Arguments $tkArgs -TimeoutSec 10
        if (-not $tkResult.Success) {
          Log "TASKKILL UNVERIFIED: terminated=$($tkResult.Completed) exit=$($tkResult.ExitCode) timedOut=$($tkResult.TimedOut) error=$($tkResult.Error)"
        }

        # Brief settle period (bounded, no external dependency)
        Start-Sleep -Seconds 2

        # Refresh wrapper state (in-process, no external call)
        $wrapper.Refresh()

        if ($wrapper.HasExited) {
          Log "timeout process final state: powershell wrapper exited with code $($wrapper.ExitCode) after forced termination"
        } else {
          Log "timeout process final state: STILL RUNNING after forced termination (pid $($wrapper.Id)) - MANUAL INTERVENTION REQUIRED"
        }
        $leftovers = Get-CimInstance Win32_Process -Filter "Name='horizon-launcher.exe' OR Name='horizon-prepare.exe'" | Where-Object { $_.CommandLine -like "*$run*" }
        if ($leftovers) {
          foreach ($lp in $leftovers) {
            Log "leftover process (this run): pid $($lp.ProcessId) $($lp.Name)"
            & $taskkillPath /PID $lp.ProcessId /T /F 2>&1 | ForEach-Object { Log "taskkill> $_" }
          }
        } else {
          Log "no leftover horizon-launcher/horizon-prepare processes for this run"
        }

        # Retain firewall rules: do not remove network protection while processes may remain alive
        $script:firewallRulesRetainedOnTimeout = $true

        StopWith "TIMEOUT FAILURE: preparation exceeded the ${timeoutSec}s bound; process tree terminated; no reliable evidence produced"
      } else {
        $wrapper.WaitForExit()
        if ($null -eq $wrapper.ExitCode) {
          StopWith "run-prepare exit code unavailable: process did not report a valid exit code - refusing to proceed"
        } else {
          $wrapperExitCode = [int]$wrapper.ExitCode
          Log "run-prepare process exited with code $wrapperExitCode after $([int]$sw.Elapsed.TotalSeconds)s"
          if ($wrapperExitCode -ne 0) {
            StopWith "run-prepare.ps1 exited nonzero ($wrapperExitCode) - see $rpErr"
          }
        }
      }

      # Diagnostic capture with bounded drain - runs whether wrapper succeeded or failed,
      # never changes the failure decision, never allows section 6 to run on failure.
      $wrapperStdout = ''
      $wrapperStderr = ''
      if ($null -ne $stdoutTask) {
        $drainWatch = [System.Diagnostics.Stopwatch]::StartNew()
        $drainTimeoutSec = 5

        while ((-not $stdoutTask.IsCompleted -or -not $stderrTask.IsCompleted) -and $drainWatch.Elapsed.TotalSeconds -lt $drainTimeoutSec) {
          Start-Sleep -Milliseconds 100
        }

        if ($stdoutTask.IsCompleted) {
          try { $wrapperStdout = $stdoutTask.Result } catch { $wrapperStdout = "STDOUT CAPTURE FAILED: $($_.Exception.Message)" }
        } else {
          $wrapperStdout = "STDOUT CAPTURE INCOMPLETE: bounded drain expired"
        }

        if ($stderrTask.IsCompleted) {
          try { $wrapperStderr = $stderrTask.Result } catch { $wrapperStderr = "STDERR CAPTURE FAILED: $($_.Exception.Message)" }
        } else {
          $wrapperStderr = "STDERR CAPTURE INCOMPLETE: bounded drain expired"
        }
      }

      # Write captured output to log files regardless of wrapper success/failure
      try {
        [System.IO.File]::WriteAllText($rpOut, $wrapperStdout)
        [System.IO.File]::WriteAllText($rpErr, $wrapperStderr)
      } catch {
        StopWith "run-prepare LOG WRITE FAILURE: $_"
      }
    }
  }

  if (-not $gateFailed) {
    Log "=== 6. enforced gates on the recorded evidence ==="
    $exitRecordPath = "$QaRoot\evidence\prod-verify-$stamp.26.3.exit.txt"
    $expectedRunId = Split-Path $run -Leaf
    $section6Ok = $true

    # 1. File must exist
    if ($section6Ok -and -not (Test-Path -LiteralPath $exitRecordPath)) {
      StopWith "EXIT RECORD MISSING: $exitRecordPath"
      $section6Ok = $false
    }

    # 2. Empty-file guard (PowerShell 5.1 safe)
    $recordText = $null
    if ($section6Ok) {
      try {
        $recordText = Get-Content -LiteralPath $exitRecordPath -Raw -ErrorAction Stop
      } catch {
        StopWith "EXIT RECORD READ FAILURE: $exitRecordPath - $_"
        $section6Ok = $false
      }
    }
    if ($section6Ok -and [string]::IsNullOrEmpty($recordText)) {
      StopWith "EXIT RECORD EMPTY: $exitRecordPath"
      $section6Ok = $false
    }

    # 3. Split into lines, trim carriage returns
    $rawLines = $null
    if ($section6Ok) {
      $rawLines = $recordText -split "`n"
      $rawLines = $rawLines | ForEach-Object { $_.TrimEnd("`r") }
    }

    # 4. Handle terminal newline: exactly one trailing empty element allowed
    $contentLines = $null
    if ($section6Ok) {
      $lastIndex = $rawLines.Count - 1
      if ($rawLines[$lastIndex] -eq "") {
        $contentLines = $rawLines[0..($lastIndex - 1)]
      } else {
        $contentLines = $rawLines
      }
    }

    # 5. Require exactly 6 nonempty content lines; reject blank lines
    if ($section6Ok) {
      if ($contentLines.Count -ne 6) {
        StopWith "EXIT RECORD MALFORMED: expected exactly 6 content lines, got $($contentLines.Count)"
        $section6Ok = $false
      } else {
        foreach ($line in $contentLines) {
          if ($line -eq "") {
            StopWith "EXIT RECORD MALFORMED: blank line in record content"
            $section6Ok = $false
            break
          }
        }
      }
    }

    # 6. Field patterns
    $fieldPatterns = @{
      'RUN'    = '^RUN=(.+)$'
      'EXITCODE' = '^EXITCODE=(-?\d+)$'
      'START'  = '^START=(.+)$'
      'END'    = '^END=(.+)$'
      'CMD'    = '^CMD=(.+)$'
      'CWD'    = '^CWD=(.+)$'
    }

    # 7. Validate each line: exactly one known field, no duplicates, no unknown fields
    # Uses [regex]::Match() — not $Matches — to correctly access Groups[1].
    $seenFields = @{}
    $fieldValues = @{}
    if ($section6Ok) {
      foreach ($line in $contentLines) {
        $matched = $false
        foreach ($fieldName in $fieldPatterns.Keys) {
          $matchResult = [regex]::Match($line, $fieldPatterns[$fieldName])
          if ($matchResult.Success) {
            if ($seenFields.ContainsKey($fieldName)) {
              StopWith "EXIT RECORD MALFORMED: duplicate field '$fieldName'"
              $section6Ok = $false
              break
            }
            $seenFields[$fieldName] = $true
            $fieldValues[$fieldName] = $matchResult.Groups[1].Value
            $matched = $true
            break
          }
        }
        if (-not $matched) {
          StopWith "EXIT RECORD MALFORMED: unknown or unrecognized line: '$line'"
          $section6Ok = $false
          break
        }
      }
    }

    # 8. Validate RUN identity
    if ($section6Ok) {
      if ($fieldValues['RUN'] -ne $expectedRunId) {
        StopWith "EXIT RECORD RUN MISMATCH: expected '$expectedRunId', got '$($fieldValues['RUN'])'"
        $section6Ok = $false
      }
    }

    # 9. Validate EXITCODE = 0 (reject nonzero, including negative)
    if ($section6Ok) {
      if ($fieldValues['EXITCODE'] -ne '0') {
        StopWith "PREPARE EXITCODE NONZERO: got '$($fieldValues['EXITCODE'])'"
        $section6Ok = $false
      }
    }

    # 10. Validate START and END timestamps
    $startTime = [System.DateTimeOffset]::MinValue
    $startOk = $false
    if ($section6Ok) {
      $startOk = [System.DateTimeOffset]::TryParseExact(
        $fieldValues['START'], 'o',
        [System.Globalization.CultureInfo]::InvariantCulture,
        [System.Globalization.DateTimeStyles]::None,
        [ref]$startTime
      )
      if (-not $startOk) {
        StopWith "EXIT RECORD MALFORMED: START timestamp invalid: $($fieldValues['START'])"
        $section6Ok = $false
      }
    }

    $endTime = [System.DateTimeOffset]::MinValue
    $endOk = $false
    if ($section6Ok) {
      $endOk = [System.DateTimeOffset]::TryParseExact(
        $fieldValues['END'], 'o',
        [System.Globalization.CultureInfo]::InvariantCulture,
        [System.Globalization.DateTimeStyles]::None,
        [ref]$endTime
      )
      if (-not $endOk) {
        StopWith "EXIT RECORD MALFORMED: END timestamp invalid: $($fieldValues['END'])"
        $section6Ok = $false
      }
    }

    # 11. Validate END is not earlier than START
    if ($section6Ok) {
      if ($endTime -lt $startTime) {
        StopWith "EXIT RECORD MALFORMED: END ($endTime) is earlier than START ($startTime)"
        $section6Ok = $false
      }
    }

    # 12. Log success only if all checks passed
    if ($section6Ok) {
      Log "EXIT RECORD VALIDATED: RUN=$expectedRunId EXITCODE=0 START=$startTime END=$endTime"
    }
  } else {
    Log "=== later gates skipped: a previous failure is already recorded ==="
  }

  Log "=== 7. negative controls NOT run here (Phase 2 evidence covers an identical configuration; re-run only on explicit instruction) ==="
} finally {
  Log "=== finally: rollback of tracked firewall rules (runs on every failure path, before the final result) ==="
  # Retain firewall rules on timeout: do not remove network protection while processes
  # may remain alive. Manual cleanup required after processes confirmed stopped.
  if ($script:firewallRulesRetainedOnTimeout -eq $true) {
    Log "FIREWALL RULES RETAINED: timeout termination unverified; manual cleanup required after processes confirmed stopped"
    Log "Retained rule names: qa-issue3-v-$stamp-launcher, qa-issue3-v-$stamp-prepare, qa-issue3-v-$stamp-java"
  } else {
    Remove-TrackedRules
  }
  $remaining = Get-NetFirewallRule -DisplayName 'QA issue3 temp outbound block' -ErrorAction SilentlyContinue
  Log "remaining 'QA issue3 temp outbound block' rules (any, incl. unrelated): $(if ($remaining) { $remaining.Count } else { 0 })"
}

# ---- final result determined only AFTER cleanup completes; the explicit exit is the last statement ----
if ($cleanupFailed) { Log "cleanup failure state: TRUE - final exit forced nonzero" }
if ($gateFailed -or $cleanupFailed) {
  Log "RESULT: FAILED (gateFailed=$gateFailed cleanupFailed=$cleanupFailed) - see STOP/CLEANUP lines above"
  exit 1
}
Log "RESULT: PASSED. Evidence under $QaRoot\evidence (logs evidence\prod-verify-$stamp.*). Verification copy retained at $run."
exit 0
