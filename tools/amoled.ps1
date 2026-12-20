# Recolours assets/lion-256.png from Brave orange to a pure-black AMOLED field
# (white lion kept, anti-aliased edges mapped to grayscale), then rebuilds
# assets/lion.b64 for the embedded chrome UI. Run tools/make_icon.ps1 afterwards
# for the .ico + .rgba, which both read lion-256.png.
#
# Source of truth is the untouched orange mark. Keep it: re-running this script
# must be idempotent, and it is only idempotent while it reads the backup.
Add-Type -AssemblyName System.Drawing
$root = Split-Path -Parent $PSScriptRoot
$png = Join-Path $root 'assets\lion-256.png'
$backup = Join-Path $root 'assets\lion-orange-256.png'
if (-not (Test-Path $backup)) { Copy-Item $png $backup }
$src = [System.Drawing.Bitmap]::FromFile($backup)
$w = $src.Width; $h = $src.Height
$dst = New-Object System.Drawing.Bitmap $w, $h, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)

# The orange field is flat (255,85,0) at the top of the shield and (255,32,0) at
# the bottom, so its brightest pixel lands at luminance 0.299*255 + 0.587*85 =
# ~126. The white lion sits at 255. Anything at or below FIELD_LUM is field ->
# pure black; anything above is a field/white blend, mapped straight to gray.
# That keeps the AA edge smooth and leaves no orange fringe: output pixels are
# always R == G == B.
$fieldLum = 128.0
$span = 255.0 - $fieldLum
$black = 0; $white = 0; $gray = 0

for ($y = 0; $y -lt $h; $y++) {
  for ($x = 0; $x -lt $w; $x++) {
    $c = $src.GetPixel($x, $y)
    if ($c.A -eq 0) { continue }
    $lum = 0.299 * $c.R + 0.587 * $c.G + 0.114 * $c.B
    $t = ($lum - $fieldLum) / $span
    if ($t -lt 0.0) { $t = 0.0 } elseif ($t -gt 1.0) { $t = 1.0 }
    $v = [int][Math]::Round(255.0 * $t)
    if ($v -eq 0) { $black++ } elseif ($v -eq 255) { $white++ } else { $gray++ }
    $dst.SetPixel($x, $y, [System.Drawing.Color]::FromArgb($c.A, $v, $v, $v))
  }
}

$src.Dispose()
$dst.Save($png, [System.Drawing.Imaging.ImageFormat]::Png)
$dst.Dispose()
$bytes = [System.IO.File]::ReadAllBytes($png)
[System.IO.File]::WriteAllText((Join-Path $root 'assets\lion.b64'), [Convert]::ToBase64String($bytes))
"amoled lion-256.png {0} bytes  black={1} white={2} gray={3}" -f $bytes.Length, $black, $white, $gray
