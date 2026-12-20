# Rebuilds assets/bravest.ico (multi-size, PNG-compressed) and assets/lion.rgba
# (64x64 raw RGBA for tao's runtime window icon) from the colour lion source.
# No Python on this box; System.Drawing is the only image stack available.
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$srcPath = Join-Path $root 'assets\lion-256.png'
if (-not (Test-Path $srcPath)) { throw "missing $srcPath" }
$src = [System.Drawing.Image]::FromFile($srcPath)

function Resized([System.Drawing.Image]$img, [int]$s) {
  $bmp = New-Object System.Drawing.Bitmap $s, $s
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.Clear([System.Drawing.Color]::Transparent)
  $g.DrawImage($img, 0, 0, $s, $s)
  $g.Dispose()
  return $bmp
}

# --- ICO: every size the shell asks for, PNG payloads (Vista+) ---
$sizes = 16, 20, 24, 32, 40, 48, 64, 96, 128, 256
$blobs = @()
foreach ($s in $sizes) {
  $bmp = Resized $src $s
  $ms = New-Object System.IO.MemoryStream
  $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
  $blobs += , $ms.ToArray()
  $bmp.Dispose()
}

$out = New-Object System.IO.MemoryStream
$bw = New-Object System.IO.BinaryWriter $out
$bw.Write([UInt16]0)            # reserved
$bw.Write([UInt16]1)            # type: icon
$bw.Write([UInt16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
  $s = $sizes[$i]
  $dim = if ($s -ge 256) { 0 } else { $s }
  $bw.Write([byte]$dim)         # width  (0 = 256)
  $bw.Write([byte]$dim)         # height
  $bw.Write([byte]0)            # palette
  $bw.Write([byte]0)            # reserved
  $bw.Write([UInt16]1)          # planes
  $bw.Write([UInt16]32)         # bpp
  $bw.Write([UInt32]$blobs[$i].Length)
  $bw.Write([UInt32]$offset)
  $offset += $blobs[$i].Length
}
foreach ($b in $blobs) { $bw.Write($b) }
$bw.Flush()
$icoPath = Join-Path $root 'assets\bravest.ico'
[System.IO.File]::WriteAllBytes($icoPath, $out.ToArray())
$bw.Dispose(); $out.Dispose()

# --- raw RGBA for tao::window::Icon::from_rgba (top-down, straight alpha) ---
$s = 64
$bmp = Resized $src $s
$rect = New-Object System.Drawing.Rectangle 0, 0, $s, $s
$data = $bmp.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::ReadOnly,
                      [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$stride = $data.Stride
$buf = New-Object byte[] ($stride * $s)
[System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $buf, 0, $buf.Length)
$bmp.UnlockBits($data)
$bmp.Dispose()
$rgba = New-Object byte[] ($s * $s * 4)
for ($y = 0; $y -lt $s; $y++) {
  for ($x = 0; $x -lt $s; $x++) {
    $si = $y * $stride + $x * 4
    $di = ($y * $s + $x) * 4
    $rgba[$di]     = $buf[$si + 2]   # R <- B
    $rgba[$di + 1] = $buf[$si + 1]   # G
    $rgba[$di + 2] = $buf[$si]       # B <- R
    $rgba[$di + 3] = $buf[$si + 3]   # A
  }
}
$rgbaPath = Join-Path $root 'assets\lion.rgba'
[System.IO.File]::WriteAllBytes($rgbaPath, $rgba)

$src.Dispose()
"ico  {0} bytes  {1}" -f (Get-Item $icoPath).Length, $icoPath
"rgba {0} bytes  {1}" -f (Get-Item $rgbaPath).Length, $rgbaPath
