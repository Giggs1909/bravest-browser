# Builds the Bravest mark: the real Brave lion recoloured to pure black
# (AMOLED), transparent background, scaled to the same tile coverage as
# Brave's own icon. Brave's 256px frame measures 218x256 of artwork inside a
# 256 canvas: full height, 85% width, nothing but the lion. This matches it.
Add-Type -AssemblyName System.Drawing

$root  = Split-Path -Parent $PSScriptRoot
$b64   = (Get-Content (Join-Path $PSScriptRoot 'lion.b64') -Raw).Trim()
$raw   = [System.Drawing.Image]::FromStream((New-Object System.IO.MemoryStream(, [Convert]::FromBase64String($b64))))
$out   = Join-Path $PSScriptRoot 'bravest.ico'
$sizes = 16, 24, 32, 48, 64, 128, 256

# The source canvas is 128x128 but the emblem only occupies a 39x45 box in the
# middle. Crop to the alpha bbox so the lion fills the tile like Brave's does.
$src = New-Object System.Drawing.Bitmap $raw
$minx = $src.Width; $miny = $src.Height; $maxx = -1; $maxy = -1
for ($y = 0; $y -lt $src.Height; $y++) {
    for ($x = 0; $x -lt $src.Width; $x++) {
        if ($src.GetPixel($x, $y).A -gt 8) {
            if ($x -lt $minx) { $minx = $x }
            if ($x -gt $maxx) { $maxx = $x }
            if ($y -lt $miny) { $miny = $y }
            if ($y -gt $maxy) { $maxy = $y }
        }
    }
}
if ($maxx -lt 0) { throw "lion.b64 is fully transparent" }
$crop = New-Object System.Drawing.Rectangle($minx, $miny, ($maxx - $minx + 1), ($maxy - $miny + 1))
$art  = $src.Clone($crop, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)

# Recolour: the red/orange shield body becomes AMOLED black, the white lion
# face stays white. Saturation tells them apart (orange ~1.0, white ~0.0), so
# anti-aliased edges land on the nearest of the two instead of going muddy.
$lion = New-Object System.Drawing.Bitmap($art.Width, $art.Height, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
for ($y = 0; $y -lt $art.Height; $y++) {
    for ($x = 0; $x -lt $art.Width; $x++) {
        $c = $art.GetPixel($x, $y)
        $mx = [Math]::Max($c.R, [Math]::Max($c.G, $c.B))
        $mn = [Math]::Min($c.R, [Math]::Min($c.G, $c.B))
        $sat = $(if ($mx -eq 0) { 0 } else { ($mx - $mn) / $mx })
        if ($sat -gt 0.35) {
            $lion.SetPixel($x, $y, [System.Drawing.Color]::FromArgb($c.A, 0, 0, 0))
        } else {
            $lion.SetPixel($x, $y, [System.Drawing.Color]::FromArgb($c.A, 255, 255, 255))
        }
    }
}
$art.Dispose(); $src.Dispose(); $raw.Dispose()
Write-Host ("lion: {0}x{1} alpha crop, black, aspect {2:N3}" -f $lion.Width, $lion.Height, ($lion.Width / $lion.Height))

$frames = @()
foreach ($s in $sizes) {
    $bmp = New-Object System.Drawing.Bitmap($s, $s, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode     = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode   = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)

    # Brave's own geometry: artwork spans the full tile height, width follows
    # the mark's aspect, horizontally centred. No plate behind it.
    $dh = [single]$s
    $dw = [single]($s * $lion.Width / $lion.Height)
    if ($dw -gt $s) { $dw = [single]$s; $dh = [single]($s * $lion.Height / $lion.Width) }
    $g.DrawImage($lion, [single](($s - $dw) / 2), [single](($s - $dh) / 2), $dw, $dh)
    $g.Dispose()

    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    if ($s -eq 256) { $bmp.Save((Join-Path $root 'icon-preview.png'), [System.Drawing.Imaging.ImageFormat]::Png) }
    $bmp.Dispose()
    $frames += , $ms.ToArray()
    $ms.Dispose()
}
$lion.Dispose()

$fs = [System.IO.File]::Create($out)
$bw = New-Object System.IO.BinaryWriter($fs)
$bw.Write([UInt16]0); $bw.Write([UInt16]1); $bw.Write([UInt16]$frames.Count)
$offset = 6 + 16 * $frames.Count
for ($i = 0; $i -lt $frames.Count; $i++) {
    $s = $sizes[$i]
    $bw.Write([Byte]$(if ($s -ge 256) { 0 } else { $s }))
    $bw.Write([Byte]$(if ($s -ge 256) { 0 } else { $s }))
    $bw.Write([Byte]0); $bw.Write([Byte]0)
    $bw.Write([UInt16]1); $bw.Write([UInt16]32)
    $bw.Write([UInt32]$frames[$i].Length)
    $bw.Write([UInt32]$offset)
    $offset += $frames[$i].Length
}
foreach ($f in $frames) { $bw.Write($f) }
$bw.Flush(); $bw.Dispose(); $fs.Dispose()

Write-Host ("bravest.ico written: {0} bytes, {1} frames" -f (Get-Item $out).Length, $frames.Count)
