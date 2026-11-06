param([int]$x=0,[int]$y=869,[int]$w=170,[int]$h=31,[int]$zoom=8,[string]$out=(Join-Path (Split-Path $PSScriptRoot -Parent) '.local/visual-checks/crop.png'))
Add-Type -AssemblyName System.Drawing
$src=[System.Drawing.Image]::FromFile((Join-Path (Split-Path $PSScriptRoot -Parent) '.local/visual-checks/shot.png'))
$bmp=New-Object System.Drawing.Bitmap ($w*$zoom),($h*$zoom)
$g=[System.Drawing.Graphics]::FromImage($bmp)
$g.InterpolationMode=[System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
$g.PixelOffsetMode=[System.Drawing.Drawing2D.PixelOffsetMode]::Half
$g.DrawImage($src,(New-Object System.Drawing.Rectangle 0,0,($w*$zoom),($h*$zoom)),(New-Object System.Drawing.Rectangle $x,$y,$w,$h),[System.Drawing.GraphicsUnit]::Pixel)
$bmp.Save($out)
"saved $out"
