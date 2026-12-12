Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$outDir = Join-Path $root "assets\icons"
New-Item -ItemType Directory -Path $outDir -Force | Out-Null
$pngPath = Join-Path $outDir "fitbox-icon.png"
$icoPath = Join-Path $outDir "fitbox.ico"
$size = 1024

function New-RoundedPath([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $path = [Drawing.Drawing2D.GraphicsPath]::new()
    $d = $r * 2
    $path.AddArc($x, $y, $d, $d, 180, 90)
    $path.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $path.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $path.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    return $path
}

function Draw-Icon([int]$s) {
    $scale = $s / 1024.0
    $bmp = [Drawing.Bitmap]::new($s, $s, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([Drawing.Color]::Transparent)

    $tilePath = New-RoundedPath (64*$scale) (64*$scale) (896*$scale) (896*$scale) (210*$scale)
    $tileBrush = [Drawing.Drawing2D.LinearGradientBrush]::new(
        [Drawing.PointF]::new(0, 64*$scale),
        [Drawing.PointF]::new(0, 960*$scale),
        [Drawing.ColorTranslator]::FromHtml("#1d232a"),
        [Drawing.ColorTranslator]::FromHtml("#0d1014")
    )
    $g.FillPath($tileBrush, $tilePath)
    $borderPen = [Drawing.Pen]::new([Drawing.Color]::FromArgb(140,252,76,2), [Math]::Max(1, 14*$scale))
    $borderPen.Alignment = [Drawing.Drawing2D.PenAlignment]::Inset
    $g.DrawPath($borderPen, $tilePath)

    $accentBrush = [Drawing.Drawing2D.LinearGradientBrush]::new(
        [Drawing.PointF]::new(250*$scale, 224*$scale),
        [Drawing.PointF]::new(750*$scale, 794*$scale),
        [Drawing.ColorTranslator]::FromHtml("#ff7a12"),
        [Drawing.ColorTranslator]::FromHtml("#fc4c02")
    )
    foreach ($bar in @(
        @(250,224,118,570,46),
        @(250,224,500,118,46),
        @(250,462,360,108,44)
    )) {
        $p = New-RoundedPath ($bar[0]*$scale) ($bar[1]*$scale) ($bar[2]*$scale) ($bar[3]*$scale) ($bar[4]*$scale)
        $g.FillPath($accentBrush, $p)
        $p.Dispose()
    }

    $points = [Drawing.PointF[]]@(
        [Drawing.PointF]::new(176*$scale,770*$scale),
        [Drawing.PointF]::new(322*$scale,674*$scale),
        [Drawing.PointF]::new(438*$scale,764*$scale),
        [Drawing.PointF]::new(562*$scale,586*$scale),
        [Drawing.PointF]::new(694*$scale,670*$scale),
        [Drawing.PointF]::new(850*$scale,448*$scale)
    )
    $routePen = [Drawing.Pen]::new([Drawing.Color]::FromArgb(255,238,244,248), [Math]::Max(1, 46*$scale))
    $routePen.StartCap = [Drawing.Drawing2D.LineCap]::Round
    $routePen.EndCap = [Drawing.Drawing2D.LineCap]::Round
    $routePen.LineJoin = [Drawing.Drawing2D.LineJoin]::Round
    $g.DrawLines($routePen, $points)
    $dot = [Math]::Max(1, 30*$scale)
    $g.FillEllipse([Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(255,238,244,248)), (850*$scale)-$dot, (448*$scale)-$dot, $dot*2, $dot*2)

    $routePen.Dispose()
    $accentBrush.Dispose()
    $borderPen.Dispose()
    $tileBrush.Dispose()
    $tilePath.Dispose()
    $g.Dispose()
    return $bmp
}

$icon = Draw-Icon $size
$icon.Save($pngPath, [Drawing.Imaging.ImageFormat]::Png)
$icon.Dispose()

$sizes = @(16,20,24,32,40,48,64,96,128,256)
$entries = New-Object System.Collections.Generic.List[object]
foreach ($s in $sizes) {
    $bmp = Draw-Icon $s
    $ms = [IO.MemoryStream]::new()
    $bmp.Save($ms, [Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    $bytes = $ms.ToArray()
    $ms.Dispose()
    $entries.Add([pscustomobject]@{ Size=$s; Bytes=$bytes })
}

$offset = 6 + (16 * $entries.Count)
$fs = [IO.File]::Create($icoPath)
$bw = [IO.BinaryWriter]::new($fs)
$bw.Write([UInt16]0)
$bw.Write([UInt16]1)
$bw.Write([UInt16]$entries.Count)
foreach ($entry in $entries) {
    $dim = if ($entry.Size -ge 256) { 0 } else { $entry.Size }
    $bw.Write([byte]$dim)
    $bw.Write([byte]$dim)
    $bw.Write([byte]0)
    $bw.Write([byte]0)
    $bw.Write([UInt16]1)
    $bw.Write([UInt16]32)
    $bw.Write([UInt32]$entry.Bytes.Length)
    $bw.Write([UInt32]$offset)
    $offset += $entry.Bytes.Length
}
foreach ($entry in $entries) { $bw.Write($entry.Bytes) }
$bw.Flush()
$bw.Dispose()
$fs.Dispose()

Write-Output $pngPath
Write-Output $icoPath