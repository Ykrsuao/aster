param([int]$x0,[int]$x1,[int]$y0,[int]$y1,[string]$label)
# Per-row ink (difference from the background sampled at x0,y0) within the column band x0..x1.
Add-Type -AssemblyName System.Drawing
$img=[System.Drawing.Bitmap]::FromFile((Join-Path (Split-Path $PSScriptRoot -Parent) '.local/visual-checks/shot.png'))
$bg=$img.GetPixel($x0,$y0)
"$label  cols $x0..$x1  bg=$($bg.R),$($bg.G),$($bg.B)"
for($y=$y0;$y -le $y1;$y++){
  $ink=0.0
  for($x=$x0;$x -le $x1;$x++){ $p=$img.GetPixel($x,$y); $ink += (([int]$bg.R-$p.R)+([int]$bg.G-$p.G)+([int]$bg.B-$p.B))/765.0 }
  "{0,4} {1,6:N2}" -f $y,$ink
}
