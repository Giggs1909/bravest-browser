# Capture the Bravest window even when real Brave is maximised on top.
# Pushes Brave aside, verifies the foreground handle really is Bravest,
# grabs the frame, then restores Brave. Usage: .\tools\shot.ps1 shotNN.png
param([string]$Out = "shot.png")

Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public class Shot {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x,int y,int cx,int cy,uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L,T,R,B; }
}
'@
[Shot]::SetProcessDpiAwarenessContext([IntPtr]-4) | Out-Null

$app = Get-Process bravest -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $app) { throw "bravest has no window" }
$h = $app.MainWindowHandle

$real = Get-Process brave -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
$hr = [IntPtr]::Zero
if ($real) { $hr = $real.MainWindowHandle; [Shot]::ShowWindow($hr, 6) | Out-Null; Start-Sleep -Milliseconds 700 }

[Shot]::SetWindowPos($h, [IntPtr]0, 0,0,0,0, 0x0013) | Out-Null
[Shot]::ShowWindow($h, 9) | Out-Null
[Shot]::SetForegroundWindow($h) | Out-Null
Start-Sleep -Milliseconds 1100

$fg = [Shot]::GetForegroundWindow()
$r = New-Object Shot+RECT
[Shot]::GetWindowRect($h, [ref]$r) | Out-Null
$w = $r.R - $r.L; $ht = $r.B - $r.T

$bmp = New-Object System.Drawing.Bitmap $w, $ht
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($r.L, $r.T, 0, 0, (New-Object System.Drawing.Size $w, $ht))
$bmp.Save((Join-Path $PWD $Out), [System.Drawing.Imaging.ImageFormat]::Png)

function px($x,$y){
  if ($x -lt 0 -or $y -lt 0 -or $x -ge $w -or $y -ge $ht) { return "oob" }
  $c = $bmp.GetPixel($x,$y); "{0},{1} #{2:X2}{3:X2}{4:X2}" -f $x,$y,$c.R,$c.G,$c.B
}
"rect      : $($r.L),$($r.T) -> $($r.R),$($r.B)  ($w x $ht)"
"title     : $($app.MainWindowTitle)"
"fg-match  : $($fg -eq $h)"
"addr(300,90): $(px 300 90)"
"topedge(300,2): $(px 300 2)"
"botedge(300,119): $(px 300 119)"
"strip(600,30): $(px 600 30)"
"content(300,200): $(px 300 200)"
$bmp.Dispose()
if ($hr -ne [IntPtr]::Zero) { [Shot]::ShowWindow($hr, 9) | Out-Null }
