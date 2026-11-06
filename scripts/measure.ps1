Add-Type -AssemblyName System.Drawing
$src = New-Object System.Drawing.Bitmap (Join-Path (Split-Path $PSScriptRoot -Parent) '.local/visual-checks/shot.png')

function Measure-Rows([int]$y0, [int]$y1, [int]$ax0, [int]$ax1, [int]$bx0, [int]$bx1, [string]$title) {
    Write-Output "== $title  (y $y0..$y1; icon x $ax0..$ax1; text x $bx0..$bx1)"
    $aSum = 0.0; $aW = 0.0; $bSum = 0.0; $bW = 0.0
    for ($y = $y0; $y -le $y1; $y++) {
        $a = 0.0; $b = 0.0
        for ($x = $ax0; $x -le $ax1; $x++) { $p = $src.GetPixel($x, $y); $a += (255 - [Math]::Min($p.R, [Math]::Min($p.G, $p.B))) / 255.0 }
        for ($x = $bx0; $x -le $bx1; $x++) { $p = $src.GetPixel($x, $y); $b += (255 - [Math]::Min($p.R, [Math]::Min($p.G, $p.B))) / 255.0 }
        $aSum += $a * $y; $aW += $a; $bSum += $b * $y; $bW += $b
        $bar = ('#' * [Math]::Min(40, [int][Math]::Round($a * 4)))
        $bar2 = ('#' * [Math]::Min(40, [int][Math]::Round($b)))
        Write-Output ("{0,4}  icon {1,5:F1} {2,-14} text {3,6:F1} {4}" -f $y, $a, $bar, $b, $bar2)
    }
    if ($aW -gt 0 -and $bW -gt 0) {
        Write-Output ("   ink-weighted center: icon {0:F2}  text {1:F2}  diff(text-icon) {2:F2}" -f ($aSum / $aW), ($bSum / $bW), (($bSum / $bW) - ($aSum / $aW)))
    }
}

Measure-Rows 92 118 18 34 40 70 'sidebar 项目 row'
Measure-Rows 122 148 18 34 40 96 'sidebar 定时任务 row'
Measure-Rows 462 520 620 640 644 770 'tray row'
$src.Dispose()
