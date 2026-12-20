param([Parameter(Mandatory=$true)][string]$Out)
Add-Type -AssemblyName System.Drawing
$src = @'
using System;
using System.Runtime.InteropServices;
using System.Drawing;
public class PW {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder sb, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, System.Text.StringBuilder sb, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr h);
  [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr h, IntPtr dc);
  [DllImport("gdi32.dll")] public static extern IntPtr CreateCompatibleDC(IntPtr dc);
  [DllImport("gdi32.dll")] public static extern IntPtr CreateCompatibleBitmap(IntPtr dc, int w, int h);
  [DllImport("gdi32.dll")] public static extern IntPtr SelectObject(IntPtr dc, IntPtr o);
  [DllImport("gdi32.dll")] public static extern bool DeleteObject(IntPtr o);
  [DllImport("gdi32.dll")] public static extern bool DeleteDC(IntPtr dc);
  public struct RECT { public int L, T, R, B; }
  public static string Grab(string path) {
    SetProcessDPIAware();
    IntPtr found = IntPtr.Zero; string title = "";
    EnumWindows((h, l) => {
      if (!IsWindowVisible(h)) return true;
      var sb = new System.Text.StringBuilder(256); GetWindowText(h, sb, 256);
      var cb = new System.Text.StringBuilder(256); GetClassName(h, cb, 256);
      if (cb.ToString() == "Window Class" && sb.ToString().EndsWith(" - Bravest")) { found = h; title = sb.ToString(); return false; }
      return true;
    }, IntPtr.Zero);
    if (found == IntPtr.Zero) return "NO WINDOW";
    RECT r; GetWindowRect(found, out r);
    int w = r.R - r.L, hh = r.B - r.T;
    IntPtr sdc = GetDC(IntPtr.Zero);
    IntPtr mdc = CreateCompatibleDC(sdc);
    IntPtr bmp = CreateCompatibleBitmap(sdc, w, hh);
    IntPtr old = SelectObject(mdc, bmp);
    PrintWindow(found, mdc, 2);
    SelectObject(mdc, old);
    using (var img = Image.FromHbitmap(bmp)) { img.Save(path, System.Drawing.Imaging.ImageFormat.Png); }
    DeleteObject(bmp); DeleteDC(mdc); ReleaseDC(IntPtr.Zero, sdc);
    return title + " " + w + "x" + hh;
  }
}
'@
Add-Type -TypeDefinition $src -ReferencedAssemblies System.Drawing
[PW]::Grab($Out)
