# Bench typing helper: activate Bravest, optional click, type text into the
# focused control, optional Enter, optional capture. Coordinates are physical px
# relative to the window's top-left corner. Usage: .\tools\type.ps1 -ClickX 600 -ClickY 90 -Text example.com -Enter
param(
  [int]$ClickX = -1,
  [int]$ClickY = -1,
  [string]$Text = '',
  [switch]$Enter,
  [switch]$SelectAll,
  [string]$Shot = '',
  [int]$WaitMs = 1500
)

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices;
public class Typ {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x,int y,int cx,int cy,uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, ref uint pid);
  [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool f);
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint f, IntPtr e);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L,T,R,B; }
}
'@
[Typ]::SetProcessDpiAwarenessContext([IntPtr]-4) | Out-Null

$app = Get-Process bravest -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $app) { throw "bravest has no window" }
$h = $app.MainWindowHandle
$title = $app.MainWindowTitle
if ($title -notmatch 'Bravest') { throw "foreground candidate is not Bravest: $title" }

foreach ($name in 'Taskmgr','ApplicationFrameHost','SystemSettings') {
  Get-Process $name -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } |
    ForEach-Object { [Typ]::ShowWindow($_.MainWindowHandle, 6) | Out-Null }
}
if ([Typ]::IsIconic($h)) { [Typ]::ShowWindow($h, 9) | Out-Null; Start-Sleep -Milliseconds 400 }
[Typ]::SetWindowPos($h, [IntPtr]0, 0,0,0,0, 0x0013) | Out-Null
[Typ]::ShowWindow($h, 9) | Out-Null
[Typ]::BringWindowToTop($h) | Out-Null
for ($i = 0; $i -lt 3 -and [Typ]::GetForegroundWindow() -ne $h; $i++) {
  $fg = [Typ]::GetForegroundWindow()
  [uint32]$pidFg = 0; [uint32]$pidMe = 0
  $tidFg = [Typ]::GetWindowThreadProcessId($fg, [ref]$pidFg)
  $tidMe = [Typ]::GetWindowThreadProcessId($h, [ref]$pidMe)
  [Typ]::AttachThreadInput($tidFg, $tidMe, $true) | Out-Null
  [Typ]::BringWindowToTop($h) | Out-Null
  [Typ]::SetForegroundWindow($h) | Out-Null
  [Typ]::AttachThreadInput($tidFg, $tidMe, $false) | Out-Null
  Start-Sleep -Milliseconds 300
}
Start-Sleep -Milliseconds 450

$r = New-Object Typ+RECT
[Typ]::GetWindowRect($h, [ref]$r) | Out-Null
$w = $r.R - $r.L; $ht = $r.B - $r.T

function Click-Bravest([int]$cx, [int]$cy) {
  $ax = $r.L + $cx; $ay = $r.T + $cy
  "click     : window-rel $cx,$cy -> abs $ax,$ay"
  [Typ]::SetCursorPos($ax, $ay) | Out-Null
  Start-Sleep -Milliseconds 200
  [Typ]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 60
  [Typ]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 700
}

function Send-Key([byte]$vk, [byte]$scan) {
  [Typ]::keybd_event($vk, $scan, 0, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 40
  [Typ]::keybd_event($vk, $scan, 2, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 60
}

if ($ClickX -ge 0 -and $ClickY -ge 0) {
  Click-Bravest $ClickX $ClickY
  # First click after activation is often eaten; if the window was not focused
  # a beat ago the caller sees it in the capture, so no blind double-click.
}
if ($SelectAll) {
  [System.Windows.Forms.SendKeys]::SendWait('^a')
  Start-Sleep -Milliseconds 150
}
if ($Text -ne '') {
  "type      : $Text"
  [System.Windows.Forms.SendKeys]::SendWait($Text)
  Start-Sleep -Milliseconds 250
}
if ($Enter) {
  "key       : Enter"
  Send-Key 0x0D 0x1C
}
if ($Shot -ne '') {
  Start-Sleep -Milliseconds $WaitMs
  $bmp = New-Object System.Drawing.Bitmap $w, $ht
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($r.L, $r.T, 0, 0, (New-Object System.Drawing.Size $w, $ht))
  $path = Join-Path $PWD $Shot
  $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
  "shot      : $path ($w x $ht)"
  $bmp.Dispose()
  $now = Get-Process bravest -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
  if ($now) { "title     : $($now.MainWindowTitle)" }
}
