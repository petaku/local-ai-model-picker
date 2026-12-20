param([string]$OutDir)
Add-Type -AssemblyName System.Drawing
New-Item -ItemType Directory -Force $OutDir | Out-Null

function Draw([int]$S) {
    $bmp = New-Object Drawing.Bitmap $S, $S, ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'; $g.Clear([Drawing.Color]::Transparent)
    $u = $S / 256.0

    # rounded background with gradient
    $r = 56 * $u
    $path = New-Object Drawing.Drawing2D.GraphicsPath
    $m = 8 * $u; $w = $S - 2 * $m
    $path.AddArc($m, $m, $r, $r, 180, 90); $path.AddArc($m + $w - $r, $m, $r, $r, 270, 90)
    $path.AddArc($m + $w - $r, $m + $w - $r, $r, $r, 0, 90); $path.AddArc($m, $m + $w - $r, $r, $r, 90, 90)
    $path.CloseFigure()
    $rect = New-Object Drawing.RectangleF 0, 0, $S, $S
    $grad = New-Object Drawing.Drawing2D.LinearGradientBrush $rect, ([Drawing.Color]::FromArgb(255, 20, 50, 130)), ([Drawing.Color]::FromArgb(255, 2, 4, 14)), 55
    $blend = New-Object Drawing.Drawing2D.ColorBlend 5
    $blend.Colors = @(
        [Drawing.Color]::FromArgb(255, 42, 48, 88),
        [Drawing.Color]::FromArgb(255, 14, 17, 38),
        [Drawing.Color]::FromArgb(255, 4, 5, 12),
        [Drawing.Color]::FromArgb(255, 15, 17, 42),
        [Drawing.Color]::FromArgb(255, 2, 3, 8))
    $blend.Positions = [single[]](0.0, 0.3, 0.58, 0.8, 1.0)
    $grad.InterpolationColors = $blend
    $g.FillPath($grad, $path)

    # metallic sheen: soft light band across the upper half
    $g.SetClip($path)
    $sheenRect = New-Object Drawing.RectangleF 0, 0, $S, ($S * 0.55)
    $sheen = New-Object Drawing.Drawing2D.LinearGradientBrush $sheenRect, ([Drawing.Color]::FromArgb(62, 150, 160, 235)), ([Drawing.Color]::FromArgb(0, 150, 160, 235)), 90
    $sheen.WrapMode = 'TileFlipXY'
    $g.FillRectangle($sheen, 0, 0, $S, ($S * 0.55 + 1))
    $g.ResetClip()

    # bevel rim light
    $rim = New-Object Drawing.Pen ([Drawing.Color]::FromArgb(100, 130, 140, 215)), ([Math]::Max(1.0, 2.5 * $u))
    $g.DrawPath($rim, $path)

    $white = [Drawing.Color]::FromArgb(255, 255, 255, 255)
    $pen = New-Object Drawing.Pen $white, (13 * $u)
    $pen.LineJoin = 'Round'
    $pinPen = New-Object Drawing.Pen $white, (13 * $u)
    $pinPen.StartCap = 'Round'; $pinPen.EndCap = 'Round'

    # chip body
    $c0 = 78 * $u; $cs = 100 * $u
    $body = New-Object Drawing.Drawing2D.GraphicsPath
    $cr = 18 * $u
    $body.AddArc($c0, $c0, $cr, $cr, 180, 90); $body.AddArc($c0 + $cs - $cr, $c0, $cr, $cr, 270, 90)
    $body.AddArc($c0 + $cs - $cr, $c0 + $cs - $cr, $cr, $cr, 0, 90); $body.AddArc($c0, $c0 + $cs - $cr, $cr, $cr, 90, 90)
    $body.CloseFigure()
    $g.DrawPath($pen, $body)

    # pins
    foreach ($k in 0..2) {
        $p = (96 + $k * 32) * $u
        $g.DrawLine($pinPen, $p, 48 * $u, $p, 70 * $u)
        $g.DrawLine($pinPen, $p, 186 * $u, $p, 208 * $u)
        $g.DrawLine($pinPen, 48 * $u, $p, 70 * $u, $p)
        $g.DrawLine($pinPen, 186 * $u, $p, 208 * $u, $p)
    }
    # core
    $core = New-Object Drawing.SolidBrush $white
    $g.FillRectangle($core, 108 * $u, 108 * $u, 40 * $u, 40 * $u)
    $g.Dispose()
    return $bmp
}

$sizes = 16, 24, 32, 48, 64, 128, 256
$pngs = @()
foreach ($s in $sizes) {
    $b = Draw $s
    $ms = New-Object IO.MemoryStream
    $b.Save($ms, [Drawing.Imaging.ImageFormat]::Png)
    $pngs += , $ms.ToArray()
    if ($s -eq 256) { $b.Save((Join-Path $OutDir 'icon.png'), [Drawing.Imaging.ImageFormat]::Png) }
    $b.Dispose()
}

$out = New-Object IO.MemoryStream
$bw = New-Object IO.BinaryWriter $out
$bw.Write([uint16]0); $bw.Write([uint16]1); $bw.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $s = $sizes[$i]; $d = if ($s -ge 256) { 0 } else { $s }
    $bw.Write([byte]$d); $bw.Write([byte]$d); $bw.Write([byte]0); $bw.Write([byte]0)
    $bw.Write([uint16]1); $bw.Write([uint16]32)
    $bw.Write([uint32]$pngs[$i].Length); $bw.Write([uint32]$offset)
    $offset += $pngs[$i].Length
}
foreach ($p in $pngs) { $bw.Write($p) }
[IO.File]::WriteAllBytes((Join-Path $OutDir 'icon.ico'), $out.ToArray())
"done"
