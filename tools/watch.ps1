param([int]$Seconds = 180, [string]$Log = "$env:TEMP\opencode\watch.log")

# Watchdog: relaunch the installed Bravest, then record once a second whether
# it lives alongside Roblox so a death can be pinned to a moment and an exit code.
$app = Join-Path $env:LOCALAPPDATA 'Bravest\Application\bravest.exe'
Get-Process bravest, RobloxPlayerBeta, RobloxCrashHandler -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300
$p = Start-Process $app -WorkingDirectory (Split-Path $app) -PassThru
"$(Get-Date -Format HH:mm:ss) started pid=$($p.Id)" | Set-Content $Log
for ($i = 0; $i -lt $Seconds; $i++) {
  Start-Sleep -Seconds 1
  $p.Refresh()
  $alive = -not $p.HasExited
  $rb = @(Get-Process RobloxPlayerBeta -ErrorAction SilentlyContinue).Count
  $rc = @(Get-Process RobloxCrashHandler -ErrorAction SilentlyContinue).Count
  $tail = if ($alive) { "title=$($p.MainWindowTitle)" } else { "exit=$($p.ExitCode)" }
  Add-Content $Log ("{0} t={1} alive={2} roblox={3} crh={4} {5}" -f (Get-Date -Format HH:mm:ss), $i, $alive, $rb, $rc, $tail)
  if (-not $alive) { break }
}
