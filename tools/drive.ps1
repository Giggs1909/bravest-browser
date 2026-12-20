# Bench live-test driver for Bravest. Activates the window, then runs
# semicolon-separated steps against it:
#   click X Y | key CTRL+SHIFT+B | type TEXT | wait MS | shot NAME | enter
# Coordinates are physical px relative to the window's top-left corner.
# Refuses to act unless the window title contains "Bravest".
param([Parameter(Mandatory=$true)][string]$Steps)

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices;
public class Drv {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x,int y,int cx,int cy,uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool f);
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint f, IntPtr e);
  [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint type);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L,T,R,B; }
}
'@
[Drv]::SetProcessDpiAwarenessContext([IntPtr]-4) | Out-Null
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public class DrvWin {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder sb, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  public static IntPtr Find() {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      if (!IsWindowVisible(h)) return true;
      var sb = new StringBuilder(512);
      GetWindowText(h, sb, 512);
      if (sb.ToString().IndexOf("Bravest", StringComparison.OrdinalIgnoreCase) >= 0) {
        found = h;
        return false;
      }
      return true;
    }, IntPtr.Zero);
    return found;
  }
  public static string Title(IntPtr h) {
    var sb = new StringBuilder(512);
    GetWindowText(h, sb, 512);
    return sb.ToString();
  }
}
'@
$h = [DrvWin]::Find()
if ($h -eq [IntPtr]::Zero) { throw "bravest has no window titled Bravest" }
function Activate {
  if ([Drv]::IsIconic($h)) {
    [Drv]::keybd_event(0x12, [byte]0, 0, [IntPtr]::Zero)
    [Drv]::keybd_event(0x12, [byte]0, 2, [IntPtr]::Zero)
    [Drv]::ShowWindow($h, 9) | Out-Null
    Start-Sleep -Milliseconds 450
    [Drv]::ShowWindow($h, 3) | Out-Null
    Start-Sleep -Milliseconds 500
  }
  if ($env:DRV_DEBUG) { "  [act] post-restore iconic=$([Drv]::IsIconic($h)) fg=$([Drv]::GetForegroundWindow())" }
  # held topmost for the step so Roblox/terminal cannot sit over driven clicks;
  # cleared after the step list finishes, never left always-on-top
  [Drv]::SetWindowPos($h, [IntPtr](-1), 0,0,0,0, 0x0013) | Out-Null
  if ($env:DRV_DEBUG) { "  [act] post-topmost iconic=$([Drv]::IsIconic($h)) fg=$([Drv]::GetForegroundWindow())" }
  for ($i = 0; $i -lt 4 -and [Drv]::GetForegroundWindow() -ne $h; $i++) {
    $fg = [Drv]::GetForegroundWindow()
    [uint32]$pidFg = 0; [uint32]$pidMe = 0
    $tidFg = [Drv]::GetWindowThreadProcessId($fg, [ref]$pidFg)
    $tidMe = [Drv]::GetWindowThreadProcessId($h, [ref]$pidMe)
    [Drv]::AttachThreadInput($tidFg, $tidMe, $true) | Out-Null
    [Drv]::BringWindowToTop($h) | Out-Null
    [Drv]::SetForegroundWindow($h) | Out-Null
    [Drv]::AttachThreadInput($tidFg, $tidMe, $false) | Out-Null
    Start-Sleep -Milliseconds 200
  }
  if ($env:DRV_DEBUG) { "  [act] post-loop iconic=$([Drv]::IsIconic($h)) fg=$([Drv]::GetForegroundWindow())" }
  Start-Sleep -Milliseconds 120
}
Activate
$r = New-Object Drv+RECT
[Drv]::GetWindowRect($h, [ref]$r) | Out-Null
$w = $r.R - $r.L; $ht = $r.B - $r.T

$vkMap = @{
  ctrl = 0x11; shift = 0x10; alt = 0x12; enter = 0x0D; esc = 0x1B; escape = 0x1B
  tab = 0x09; space = 0x20; back = 0x08
  f5 = 0x74; f6 = 0x75; f11 = 0x7A; f12 = 0x7B
  left = 0x25; up = 0x26; right = 0x27; down = 0x28; home = 0x24; end = 0x23
  ',' = 0xBC; '+=' = 0xBB; '=' = 0xBB; '-' = 0xBD; '0' = 0x30
}

function Get-Vk([string]$tok) {
  $t = $tok.Trim().ToLower()
  if ($vkMap.ContainsKey($t)) { return [byte]$vkMap[$t] }
  if ($t.Length -eq 1) {
    $c = $t.ToUpper()[0]
    if (($c -ge 'A' -and $c -le 'Z') -or ($c -ge '0' -and $c -le '9')) { return [byte][int]$c }
  }
  throw "unknown key token '$tok'"
}

function Send-Chord([string]$spec) {
  $parts = $spec -split '\+'
  $vks = New-Object System.Collections.Generic.List[byte]
  foreach ($p in $parts) {
    # "ctrl+=" splits into ctrl and "" + "="? Handle '=' specially.
    if ($p -eq '') { $vks.Add([byte]0xBB) } else { $vks.Add((Get-Vk $p)) }
  }
  foreach ($v in $vks) { [Drv]::keybd_event($v, [byte][Drv]::MapVirtualKey($v, 0), 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 30 }
  Start-Sleep -Milliseconds 40
  for ($i = $vks.Count - 1; $i -ge 0; $i--) { [Drv]::keybd_event($vks[$i], [byte][Drv]::MapVirtualKey($vks[$i], 0), 2, [IntPtr]::Zero); Start-Sleep -Milliseconds 25 }
}

foreach ($raw in $Steps -split ';') {
  $s = $raw.Trim()
  if ($s -eq '') { continue }
  $sp = $s.IndexOf(' ')
  $op = if ($sp -lt 0) { $s.ToLower() } else { $s.Substring(0, $sp).ToLower() }
  $arg = if ($sp -lt 0) { '' } else { $s.Substring($sp + 1).Trim() }
  switch ($op) {
    'click' {
      $xy = $arg -split '\s+'
      Activate
      [Drv]::GetWindowRect($h, [ref]$r) | Out-Null
      $ax = $r.L + [int]$xy[0]; $ay = $r.T + [int]$xy[1]
      "click     : rel $($xy[0]),$($xy[1]) -> abs $ax,$ay  fg=$([Drv]::GetForegroundWindow())"
      [Drv]::SetForegroundWindow($h) | Out-Null
      [Drv]::SetCursorPos($ax, $ay) | Out-Null
      Start-Sleep -Milliseconds 200
      [Drv]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
      Start-Sleep -Milliseconds 60
      [Drv]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
      Start-Sleep -Milliseconds 600
    }
    'key' {
      "key       : $arg"
      Activate
      Send-Chord $arg
      Start-Sleep -Milliseconds 500
    }
    'type' {
      Activate
      "type      : $arg  fg=$([Drv]::GetForegroundWindow())"
      [System.Windows.Forms.SendKeys]::SendWait($arg)
      Start-Sleep -Milliseconds 300
    }
    'wheel' {
      "wheel     : $arg"
      Activate
      $delta = [int]$arg
      $ud = if ($delta -lt 0) { [uint32]([int64]$delta + 4294967296) } else { [uint32]$delta }
      [Drv]::SetCursorPos(($r.L + [int]($w / 2)), ($r.T + [int]($ht / 2))) | Out-Null
      Start-Sleep -Milliseconds 120
      [Drv]::mouse_event(0x0800, 0, 0, $ud, [IntPtr]::Zero)
      Start-Sleep -Milliseconds 450
    }
    'enter' {
      "enter     :"
      Activate
      [Drv]::keybd_event(0x0D, 0x1C, 0, [IntPtr]::Zero)
      Start-Sleep -Milliseconds 40
      [Drv]::keybd_event(0x0D, 0x1C, 2, [IntPtr]::Zero)
      Start-Sleep -Milliseconds 500
    }
    'wait' {
      Start-Sleep -Milliseconds ([int]$arg)
    }
    'shot' {
      Activate
      $bmp = New-Object System.Drawing.Bitmap $w, $ht
      $g = [System.Drawing.Graphics]::FromImage($bmp)
      $g.CopyFromScreen($r.L, $r.T, 0, 0, (New-Object System.Drawing.Size $w, $ht))
      $bmp.Save($arg, [System.Drawing.Imaging.ImageFormat]::Png)
      $bmp.Dispose()
      "shot      : $arg  title=$([DrvWin]::Title($h))"
    }
    'title' {
      "title     : $([DrvWin]::Title($h))"
    }
    default { "skip      : $s" }
  }
}
[Drv]::SetWindowPos($h, [IntPtr](-2), 0,0,0,0, 0x0013) | Out-Null
