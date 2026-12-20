Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public class Dbg2 {
  [DllImport("user32.dll", SetLastError=true)] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll", SetLastError=true)] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x,int y,int cx,int cy,uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool x);
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT p);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder sb, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, StringBuilder sb, int n);
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X,Y; }
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L,T,R,B; }
  public static string Desc(IntPtr h) {
    if (h == IntPtr.Zero) return "0";
    var sb = new StringBuilder(128); GetClassName(h, sb, 128);
    var st = new StringBuilder(128); GetWindowTextW(h, st, 128);
    uint pid; GetWindowThreadProcessId(h, out pid);
    string pn = "?"; try { pn = System.Diagnostics.Process.GetProcessById((int)pid).ProcessName; } catch {}
    return h.ToInt64().ToString("X") + ":" + pn + ":" + sb + ":\"" + st + "\"";
  }
}
'@
$ok = [Dbg2]::SetProcessDpiAwarenessContext([IntPtr]-4)
"dpi ok=$ok"
$app = Get-Process bravest -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $app) { throw "no bravest" }
if ($app.MainWindowTitle -notmatch 'Bravest') { throw "candidate is not Bravest: $($app.MainWindowTitle)" }
$h = $app.MainWindowHandle
if ([Dbg2]::IsIconic($h)) { [Dbg2]::ShowWindow($h, 9) | Out-Null; Start-Sleep -Milliseconds 350 }
[Dbg2]::SetWindowPos($h, [IntPtr]0, 0,0,0,0, 0x0013) | Out-Null
[Dbg2]::BringWindowToTop($h) | Out-Null
for ($i = 0; $i -lt 3 -and [Dbg2]::GetForegroundWindow() -ne $h; $i++) {
  $fg = [Dbg2]::GetForegroundWindow()
  [uint32]$pidFg = 0; [uint32]$pidMe = 0
  $tidFg = [Dbg2]::GetWindowThreadProcessId($fg, [ref]$pidFg)
  $tidMe = [Dbg2]::GetWindowThreadProcessId($h, [ref]$pidMe)
  [Dbg2]::AttachThreadInput($tidFg, $tidMe, $true) | Out-Null
  [Dbg2]::BringWindowToTop($h) | Out-Null
  [Dbg2]::SetForegroundWindow($h) | Out-Null
  [Dbg2]::AttachThreadInput($tidFg, $tidMe, $false) | Out-Null
  Start-Sleep -Milliseconds 250
}
Start-Sleep -Milliseconds 400
$r = New-Object Dbg2+RECT; [Dbg2]::GetWindowRect($h, [ref]$r) | Out-Null
"rect=$($r.L),$($r.T),$($r.R),$($r.B) fgNow=$([Dbg2]::Desc([Dbg2]::GetForegroundWindow())) isH=$([Dbg2]::GetForegroundWindow() -eq $h)"
$p = New-Object Dbg2+POINT
Get-Date -Format 'HH:mm:ss.fff' | Out-Null
"--- watch 10x100ms (preamble only):"
for ($i=0; $i -lt 10; $i++) {
  [Dbg2]::GetCursorPos([ref]$p) | Out-Null
  $ts = (Get-Date).ToString('ss.fff')
  "$ts cur=$($p.X),$($p.Y) fg=$([Dbg2]::Desc([Dbg2]::GetForegroundWindow()))"
  Start-Sleep -Milliseconds 100
}
[Dbg2]::SetForegroundWindow($h) | Out-Null
"after SetForegroundWindow: isH=$([Dbg2]::GetForegroundWindow() -eq $h) fg=$([Dbg2]::Desc([Dbg2]::GetForegroundWindow()))"
$ax = $r.L + 1720; $ay = $r.T + 300
$ok = [Dbg2]::SetCursorPos($ax, $ay); $err = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
"SetCursorPos($ax,$ay) ok=$ok err=$err"
for ($i=0; $i -lt 12; $i++) {
  [Dbg2]::GetCursorPos([ref]$p) | Out-Null
  $ts = (Get-Date).ToString('ss.fff')
  $w = [Dbg2]::WindowFromPoint($p)
  "$ts cur=$($p.X),$($p.Y) win=$([Dbg2]::Desc($w)) fgIsH=$([Dbg2]::GetForegroundWindow() -eq $h)"
  Start-Sleep -Milliseconds 60
}
