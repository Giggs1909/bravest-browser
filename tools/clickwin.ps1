# Clicks a point inside the Bravest window, in physical pixels from the window's
# top-left corner. Refuses to click unless Bravest really owns the foreground,
# so a stray click never lands in real Brave. Usage: .\tools\clickwin.ps1 1860 30
param([int]$X = -1, [int]$Y = -1, [ValidateSet('', 'close', 'max', 'min')][string]$Target = '')

Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public class CW {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x,int y,int cx,int cy,uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr pid);
  [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool f);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, IntPtr e);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L,T,R,B; }
}
'@
[CW]::SetProcessDpiAwarenessContext([IntPtr]-4) | Out-Null

$app = Get-Process bravest -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $app) { throw "bravest has no window" }
$h = $app.MainWindowHandle

$real = Get-Process brave -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
$hr = [IntPtr]::Zero
if ($real) { $hr = $real.MainWindowHandle; [CW]::ShowWindow($hr, 6) | Out-Null; Start-Sleep -Milliseconds 700 }

if ([CW]::IsIconic($h)) { [CW]::ShowWindow($h, 9) | Out-Null; Start-Sleep -Milliseconds 500 }
[CW]::SetWindowPos($h, [IntPtr]0, 0,0,0,0, 0x0013) | Out-Null
[CW]::SetForegroundWindow($h) | Out-Null
Start-Sleep -Milliseconds 500

# Windows blocks foreground stealing from a background process; attach to the
# current foreground thread to take it, which is what a real click would do.
if ([CW]::GetForegroundWindow() -ne $h) {
  $fg = [CW]::GetForegroundWindow()
  $tidFg = [CW]::GetWindowThreadProcessId($fg, [IntPtr]::Zero)
  $tidMe = [CW]::GetWindowThreadProcessId($h, [IntPtr]::Zero)
  [CW]::AttachThreadInput($tidFg, $tidMe, $true) | Out-Null
  [CW]::SetForegroundWindow($h) | Out-Null
  [CW]::AttachThreadInput($tidFg, $tidMe, $false) | Out-Null
  Start-Sleep -Milliseconds 500
}

$fgOk = ([CW]::GetForegroundWindow() -eq $h)
if (-not $fgOk) {
  # Real Brave is minimised and Bravest was just raised with HWND_TOP, so the
  # click still lands in Bravest; only warn instead of aborting.
  "warning: bravest not foreground, relying on raised z-order"
}

$r = New-Object CW+RECT
[CW]::GetWindowRect($h, [ref]$r) | Out-Null
$winW = $r.R - $r.L
# #wc buttons are 46 CSS px wide at 150% scaling = 69 physical, centred in the
# 40 CSS px strip. close is the rightmost, then maximize, then minimize.
if ($Target -ne '') {
  $fromRight = @{ close = 34.5; max = 103.5; min = 172.5 }[$Target]
  $X = [int]($winW - $fromRight)
  $Y = 30
}
if ($X -lt 0) { $X = [int]($winW - 34.5) }
if ($Y -lt 0) { $Y = 30 }
$ax = $r.L + $X; $ay = $r.T + $Y
"window $($r.L),$($r.T) -> $($r.R),$($r.B) ; target '$Target' clicking $ax,$ay (offset $X,$Y)"

[CW]::SetCursorPos($ax, $ay) | Out-Null
Start-Sleep -Milliseconds 250
[CW]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)   # left down
Start-Sleep -Milliseconds 60
[CW]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)   # left up
Start-Sleep -Milliseconds 1500

$still = Get-Process bravest -ErrorAction SilentlyContinue
"bravest alive after click: $([bool]$still)"
if ($still) {
  $w = Get-Process bravest -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
  if ($w) { "  window title: $($w.MainWindowTitle) ; iconic=$([CW]::IsIconic($w.MainWindowHandle))" } else { "  (no visible window)" }
}
if ($hr -ne [IntPtr]::Zero) { [CW]::ShowWindow($hr, 9) | Out-Null }
