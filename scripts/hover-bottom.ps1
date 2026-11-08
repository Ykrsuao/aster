Add-Type @"
using System; using System.Runtime.InteropServices;
public struct RECT { public int L, T, R, B; }
public struct PT { public int X, Y; }
public static class U {
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref PT p);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(PT p);
  [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr h, uint flags);
}
"@
$p = Get-Process ruohe | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
[U]::SetWindowPos($p.MainWindowHandle, [IntPtr](-1), 0, 0, 0, 0, 0x0003) | Out-Null
[U]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
Start-Sleep -Milliseconds 500
$r = New-Object RECT
[U]::GetClientRect($p.MainWindowHandle, [ref]$r) | Out-Null
$o = New-Object PT; $o.X = 0; $o.Y = 0
[U]::ClientToScreen($p.MainWindowHandle, [ref]$o) | Out-Null
$x = $o.X + [int]($r.R / 2)
$bottom = $o.Y + $r.B
"client origin $($o.X),$($o.Y) size $($r.R)x$($r.B)"
[U]::SetCursorPos($x, $bottom - 200) | Out-Null
Start-Sleep -Milliseconds 300
for ($y = $bottom - 60; $y -le $bottom - 3; $y += 1) {
  [U]::SetCursorPos($x, $y) | Out-Null
  Start-Sleep -Milliseconds 12
}
Start-Sleep -Milliseconds 900
$q = New-Object PT; $q.X = $x; $q.Y = $bottom - 3
$under = [U]::GetAncestor([U]::WindowFromPoint($q), 2)
"cursor at $x,$($bottom - 3); under cursor = $under; ruohe = $($p.MainWindowHandle)"
