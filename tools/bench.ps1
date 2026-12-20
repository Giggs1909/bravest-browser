# Bench test helper: activate Bravest, optional click or key, capture PNG.
# Coordinates for -ClickX/-ClickY are physical px relative to the window's top-left.
param(
  [string]$Shot = '',
  [int]$ClickX = -1,
  [int]$ClickY = -1,
  [int]$MoveX = -1,
  [int]$MoveY = -1,
  [string]$Key = '',
  [switch]$Clear,
  [int]$WaitMs = 1800
)

Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public class Bench {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x,int y,int cx,int cy,uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool f);
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint f, IntPtr e);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L,T,R,B; }
}
'@
[Bench]::SetProcessDpiAwarenessContext([IntPtr]-4) | Out-Null

function Get-Bravest {
  $p = Get-Process bravest -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
  if (-not $p) { throw "bravest has no window" }
  $p
}

function Activate-Bravest {
  param([IntPtr]$h)
  if ([Bench]::IsIconic($h)) { [Bench]::ShowWindow($h, 9) | Out-Null; Start-Sleep -Milliseconds 350 }
  # HWND_TOP raises Bravest above normal windows for the automation pass without
  # entering the topmost band, so the operator can still cover it afterwards.
  [Bench]::SetWindowPos($h, [IntPtr]0, 0,0,0,0, 0x0013) | Out-Null
  [Bench]::ShowWindow($h, 9) | Out-Null
  [Bench]::BringWindowToTop($h) | Out-Null
  for ($i = 0; $i -lt 3 -and [Bench]::GetForegroundWindow() -ne $h; $i++) {
    $fg = [Bench]::GetForegroundWindow()
    $pidFg = 0; $pidMe = 0
    $tidFg = [Bench]::GetWindowThreadProcessId($fg, [ref]$pidFg)
    $tidMe = [Bench]::GetWindowThreadProcessId($h, [ref]$pidMe)
    [Bench]::AttachThreadInput($tidFg, $tidMe, $true) | Out-Null
    [Bench]::BringWindowToTop($h) | Out-Null
    [Bench]::SetForegroundWindow($h) | Out-Null
    [Bench]::AttachThreadInput($tidFg, $tidMe, $false) | Out-Null
    Start-Sleep -Milliseconds 300
  }
  Start-Sleep -Milliseconds 500
}

$app = Get-Bravest
$h = $app.MainWindowHandle

if ($Clear) {
  # Clear overlapping utilities that steal foreground; never touch real Brave's session.
  foreach ($name in 'Taskmgr','ApplicationFrameHost','SystemSettings') {
    Get-Process $name -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } |
      ForEach-Object { [Bench]::ShowWindow($_.MainWindowHandle, 6) | Out-Null }
  }
  Start-Sleep -Milliseconds 500
}

Activate-Bravest -h $h
$fg = [Bench]::GetForegroundWindow()

$r = New-Object Bench+RECT
[Bench]::GetWindowRect($h, [ref]$r) | Out-Null
$w = $r.R - $r.L; $ht = $r.B - $r.T

if ($ClickX -ge 0 -and $ClickY -ge 0) {
  $ax = $r.L + $ClickX; $ay = $r.T + $ClickY
  "click     : window-rel $ClickX,$ClickY -> abs $ax,$ay (fg-match=$($fg -eq $h))"
  [Bench]::SetCursorPos($ax, $ay) | Out-Null
  Start-Sleep -Milliseconds 250
  [Bench]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 60
  [Bench]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 900
}

if ($MoveX -ge 0 -and $MoveY -ge 0) {
  $mx = $r.L + $MoveX; $my = $r.T + $MoveY
  "move      : window-rel $MoveX,$MoveY -> abs $mx,$my"
  [Bench]::SetCursorPos($mx, $my) | Out-Null
  Start-Sleep -Milliseconds 900
}

if ($Key -ne '') {
  $vk = @{ escape = 0x1B; esc = 0x1B; f12 = 0x7B }[$Key.ToLower()]
  if ($null -eq $vk) { throw "unknown key $Key" }
  "key       : $Key (vk=$vk)"
  [Bench]::keybd_event([byte]$vk, 0, 0, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 60
  [Bench]::keybd_event([byte]$vk, 0, 2, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 700
}

if ($Shot -ne '') {
  Start-Sleep -Milliseconds $WaitMs
  $bmp = New-Object System.Drawing.Bitmap $w, $ht
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($r.L, $r.T, 0, 0, (New-Object System.Drawing.Size $w, $ht))
  $path = Join-Path $PWD $Shot
  $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
  "shot      : $path ($w x $ht)"
  "rect      : $($r.L),$($r.T) -> $($r.R),$($r.B)  ($w x $ht)"
  "title     : $($app.MainWindowTitle)"
  "fg-match  : $([Bench]::GetForegroundWindow() -eq $h)"
  $bmp.Dispose()
}
