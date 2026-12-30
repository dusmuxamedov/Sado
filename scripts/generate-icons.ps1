# Generates Sado PNG/ICO/Android launcher assets from code (original artwork).
# Requires Windows PowerShell 5.1+ with System.Drawing (built in).
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$logoDir = Join-Path $root 'assets\logo'
$pngDir = Join-Path $logoDir 'png'
New-Item -ItemType Directory -Force $pngDir | Out-Null

function New-RoundedRectPath([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = $r * 2
    $p.AddArc($x, $y, $d, $d, 180, 90)
    $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    return $p
}

function Draw-SadoGlyph($g, [float]$size, [float]$scale, [float]$cx, [float]$cy) {
    $k = $size / 512.0 * $scale
    # Coordinates are based on the 512x512 SVG, centred around (256, 256).
    $ox = $cx - 256 * $k
    $oy = $cy - 256 * $k
    $white = [System.Drawing.Color]::FromArgb(255, 255, 255, 255)
    $cyan = [System.Drawing.Color]::FromArgb(230, 94, 234, 212)
    $cyanSoft = [System.Drawing.Color]::FromArgb(150, 94, 234, 212)
    $penW = [Math]::Max(1.5, 24 * $k)

    # Microphone capsule
    $capsule = New-RoundedRectPath ($ox + 218 * $k) ($oy + 120 * $k) (76 * $k) (152 * $k) (38 * $k)
    $b = New-Object System.Drawing.SolidBrush $white
    $g.FillPath($b, $capsule)
    $b.Dispose()

    # Stand arc
    $arcPen = [System.Drawing.Pen]::new($white, [float]$penW)
    $arcPen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $arcPen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $g.DrawArc($arcPen, $ox + 168 * $k, $oy + 188 * $k, (176 * $k), (176 * $k), 0, 180)
    $g.DrawLine($arcPen, $ox + 256 * $k, $oy + 322 * $k, $ox + 256 * $k, $oy + 376 * $k)
    $g.DrawLine($arcPen, $ox + 204 * $k, $oy + 386 * $k, $ox + 308 * $k, $oy + 386 * $k)
    $arcPen.Dispose()

    # Sound waves
    $wavePen = [System.Drawing.Pen]::new($cyan, [float][Math]::Max(1.2, 18 * $k))
    $wavePen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $wavePen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $g.DrawArc($wavePen, $ox + 100 * $k, $oy + 170 * $k, (56 * $k), (168 * $k), 110, 140)
    $g.DrawArc($wavePen, $ox + 356 * $k, $oy + 170 * $k, (56 * $k), (168 * $k), -70, 140)
    $wavePen.Dispose()

    $wavePen2 = [System.Drawing.Pen]::new($cyanSoft, [float][Math]::Max(1.0, 16 * $k))
    $wavePen2.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $wavePen2.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $g.DrawArc($wavePen2, $ox + 52 * $k, $oy + 146 * $k, (88 * $k), (216 * $k), 110, 140)
    $g.DrawArc($wavePen2, $ox + 372 * $k, $oy + 146 * $k, (88 * $k), (216 * $k), -70, 140)
    $wavePen2.Dispose()
}

function New-SadoBitmap([int]$size, [bool]$adaptive = $false) {
    $bmp = New-Object System.Drawing.Bitmap $size, $size, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.Clear([System.Drawing.Color]::Transparent)

    if (-not $adaptive) {
        $r = [Math]::Max(2.0, 112 * $size / 512.0)
        $path = New-RoundedRectPath 0 0 $size $size $r
        $rect = New-Object System.Drawing.RectangleF 0, 0, $size, $size
        $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush $rect, ([System.Drawing.Color]::FromArgb(255, 11, 18, 32)), ([System.Drawing.Color]::FromArgb(255, 14, 116, 144)), 45.0
        $g.FillPath($brush, $path)
        $brush.Dispose()
        $path.Dispose()

        # Soft glow circle
        $glowPath = New-Object System.Drawing.Drawing2D.GraphicsPath
        $glowPath.AddEllipse($size * 0.19, $size * 0.14, $size * 0.62, $size * 0.62)
        $pgb = New-Object System.Drawing.Drawing2D.PathGradientBrush $glowPath
        $pgb.CenterColor = [System.Drawing.Color]::FromArgb(52, 94, 234, 212)
        $pgb.SurroundColors = @([System.Drawing.Color]::FromArgb(0, 94, 234, 212))
        $g.FillPath($pgb, $glowPath)
        $pgb.Dispose()
        $glowPath.Dispose()
    }

    if ($adaptive) {
        # Adaptive foreground: content safely inside the centre 66% mask.
        Draw-SadoGlyph $g $size 0.60 ($size * 0.5) ($size * 0.5)
    } else {
        Draw-SadoGlyph $g $size 1.0 ($size * 0.5) ($size * 0.5)
    }
    $g.Dispose()
    return $bmp
}

$sizes = @(16, 32, 48, 64, 72, 96, 128, 144, 192, 256, 512)
foreach ($s in $sizes) {
    $bmp = New-SadoBitmap $s $false
    $bmp.Save((Join-Path $pngDir "sado-$s.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

# Windows ICO (PNG-compressed entries, Vista+ supports this).
$iconSizes = @(16, 32, 48, 64, 128, 256)
$iconDir = Join-Path $root 'apps\windows\assets'
New-Item -ItemType Directory -Force $iconDir | Out-Null
$icoPath = Join-Path $iconDir 'sado.ico'
$pngBlobs = @()
foreach ($s in $iconSizes) {
    $bmp = New-SadoBitmap $s $false
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $pngBlobs += ,$ms.ToArray()
    $ms.Dispose(); $bmp.Dispose()
}
$fs = [System.IO.File]::Create($icoPath)
$bw = New-Object System.IO.BinaryWriter $fs
$bw.Write([uint16]0); $bw.Write([uint16]1); $bw.Write([uint16]$iconSizes.Count)
$offset = 6 + 16 * $iconSizes.Count
for ($i = 0; $i -lt $iconSizes.Count; $i++) {
    $s = $iconSizes[$i]
    $dim = if ($s -ge 256) { 0 } else { $s }
    $bw.Write([byte]$dim)
    $bw.Write([byte]$dim)
    $bw.Write([byte]0); $bw.Write([byte]0)
    $bw.Write([uint16]1); $bw.Write([uint16]32)
    $bw.Write([uint32]$pngBlobs[$i].Length)
    $bw.Write([uint32]$offset)
    $offset += $pngBlobs[$i].Length
}
for ($i = 0; $i -lt $pngBlobs.Count; $i++) { $bw.Write($pngBlobs[$i]) }
$bw.Flush(); $bw.Dispose(); $fs.Dispose()

# Android launcher icons (legacy mipmaps + adaptive foreground).
$res = Join-Path $root 'apps\android\app\src\main\res'
$mipmaps = @{ 'mdpi' = 48; 'hdpi' = 72; 'xhdpi' = 96; 'xxhdpi' = 144; 'xxxhdpi' = 192 }
foreach ($kv in $mipmaps.GetEnumerator()) {
    $d = Join-Path $res ("mipmap-" + $kv.Key)
    New-Item -ItemType Directory -Force $d | Out-Null
    $bmp = New-SadoBitmap $kv.Value $false
    $bmp.Save((Join-Path $d 'ic_launcher.png'), [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}
$drawable = Join-Path $res 'drawable-nodpi'
New-Item -ItemType Directory -Force $drawable | Out-Null
$fg = New-SadoBitmap 432 $true
$fg.Save((Join-Path $drawable 'ic_launcher_foreground.png'), [System.Drawing.Imaging.ImageFormat]::Png)
$fg.Dispose()
$brand = Join-Path $res 'drawable-nodpi'
$mini = New-SadoBitmap 96 $true
$mini.Save((Join-Path $brand 'sado_mic.png'), [System.Drawing.Imaging.ImageFormat]::Png)
$mini.Dispose()

Write-Output "Icons generated under $logoDir, $iconDir, $res"
