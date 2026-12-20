Add-Type @'
using System;
using System.Runtime.InteropServices;
public class CurP {
  [DllImport("user32.dll", SetLastError=true)] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll", SetLastError=true)] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll", SetLastError=true)] public static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll", SetLastError=true)] public static extern bool GetClipCursor(out RECT r);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT p);
  [DllImport("user32.dll")] public static extern int GetClassName(IntPtr h, System.Text.StringBuilder sb, int n);
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
}
'@
$ok = [CurP]::SetProcessDpiAwarenessContext([IntPtr]-4)
$err = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
"dpiCtx ok=$ok err=$err"
"screen=$([CurP]::GetSystemMetrics(0))x$([CurP]::GetSystemMetrics(1))"
$p = New-Object CurP+POINT
[CurP]::GetCursorPos([ref]$p) | Out-Null
"before=$($p.X),$($p.Y)"
$cr = New-Object CurP+RECT
[CurP]::GetClipCursor([ref]$cr) | Out-Null
"clip=$($cr.L),$($cr.T),$($cr.R),$($cr.B)"
foreach ($t in @(@(1726,359), @(900,500), @(1726,359), @(600,400))) {
  $ok = [CurP]::SetCursorPos($t[0], $t[1])
  $e = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
  Start-Sleep -Milliseconds 120
  [CurP]::GetCursorPos([ref]$p) | Out-Null
  $h = [CurP]::WindowFromPoint($p)
  $sb = New-Object System.Text.StringBuilder 128
  if ($h -ne [IntPtr]::Zero) { [CurP]::GetClassName($h, $sb, 128) | Out-Null }
  "set $($t[0]),$($t[1]) ok=$ok err=$e -> $($p.X),$($p.Y) hwnd=0x$('{0:X}' -f $h.ToInt64()) cls=$($sb.ToString())"
}
