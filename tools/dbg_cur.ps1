param([int]$x = 1720, [int]$y = 300)
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices;
public class Drv {
  [DllImport("user32.dll", SetLastError=true)] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll", SetLastError=true)] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x,int y,int cx,int cy,uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll", SetLastError=true)] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll", SetLastError=true)] public static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll")] public static extern bool GetClipCursor(out RECT r);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool x);
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X,Y; }
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L,T,R,B; }
}
'@
$ok = [Drv]::SetProcessDpiAwarenessContext([IntPtr]-4)
"dpi ok=$ok screen=$([Drv]::GetSystemMetrics(0))x$([Drv]::GetSystemMetrics(1))"
function Cur { $p = New-Object 'Drv+POINT'; [Drv]::GetCursorPos([ref]$p) | Out-Null; "$($p.X),$($p.Y)" }
$app = Get-Process bravest -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $app) { throw "no bravest" }
$h = $app.MainWindowHandle
"brand=$($app.MainWindowTitle) h=$h current_cursor=$(Cur)"
[Drv]::SetWindowPos($h, [IntPtr]0, 0,0,0,0, 0x0013) | Out-Null
[Drv]::BringWindowToTop($h) | Out-Null
"after top: cursor=$(Cur) fg=$([Drv]::GetForegroundWindow() -eq $h)"
for ($i = 0; $i -lt 3 -and [Drv]::GetForegroundWindow() -ne $h; $i++) {
  $fg = [Drv]::GetForegroundWindow()
  [uint32]$a=0; [uint32]$b=0
  $t1 = [Drv]::GetWindowThreadProcessId($fg, [ref]$a); $t2 = [Drv]::GetWindowThreadProcessId($h, [ref]$b)
  [Drv]::AttachThreadInput($t1,$t2,$true) | Out-Null
  [Drv]::BringWindowToTop($h) | Out-Null
  [Drv]::SetForegroundWindow($h) | Out-Null
  [Drv]::AttachThreadInput($t1,$t2,$false) | Out-Null
  "fg loop $i attached: cursor=$(Cur) fgIsH=$([Drv]::GetForegroundWindow() -eq $h)"
  Start-Sleep -Milliseconds 250
}
Start-Sleep -Milliseconds 400
$r = New-Object 'Drv+RECT'; [Drv]::GetWindowRect($h, [ref]$r) | Out-Null
"rect=$($r.L),$($r.T),$($r.R),$($r.B) cursor=$(Cur)"
$ax = $r.L + $x; $ay = $r.T + $y
$cr = New-Object 'Drv+RECT'; [Drv]::GetClipCursor([ref]$cr) | Out-Null
"clip=$($cr.L),$($cr.T),$($cr.R),$($cr.B)"
[Drv]::SetForegroundWindow($h) | Out-Null
"after fg: cursor=$(Cur) fgIsH=$([Drv]::GetForegroundWindow() -eq $h)"
$ok = [Drv]::SetCursorPos($ax, $ay); $e = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
"after set($ax,$ay): ok=$ok err=$e cursor=$(Cur)"
Start-Sleep -Milliseconds 60
"after 60ms: cursor=$(Cur)"
Start-Sleep -Milliseconds 140
"after 200ms: cursor=$(Cur)"
[Drv]::GetClipCursor([ref]$cr) | Out-Null
"clip now=$($cr.L),$($cr.T),$($cr.R),$($cr.B)"
$fg = [Drv]::GetForegroundWindow()
"fg now=$fg isH=$($fg -eq $h) cursor=$(Cur)"
